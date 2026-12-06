use crate::{lexer::{Token, TokenType}, parser::{AST, pre_parse::{PreParserFunc, PreParserOutput}, tree::{ASTFuncEXPR, ASTFuncEXPROperation, parse_expr}}, ty::Type};

#[derive(Debug, Clone)]
pub enum ASTFuncSTMT {
    Scope(Vec<ASTFuncSTMT>),
    Ret(Option<ASTFuncEXPR>),
    Var((Type, bool, String, Option<ASTFuncEXPR>)),
    Set((String, ASTFuncEXPR)),
    While((ASTFuncEXPR, Box<ASTFuncSTMT>)),
    If((ASTFuncEXPR, Box<ASTFuncSTMT>, Option<Box<ASTFuncSTMT>>)),
    For((Box<ASTFuncSTMT>, Box<ASTFuncSTMT>, Box<ASTFuncSTMT>)),
    Break(),
    Continue(),
    Expr(Box<ASTFuncEXPR>),
    CppBlock(String),
    Match((ASTFuncEXPR, Vec<(Option<(Type, String)>, Vec<(Type, String)>, ASTFuncSTMT)>))
}

#[derive(Debug, Clone)]
pub struct ASTFunc {
    pub public: bool,
    pub owner: String,
    pub implementation: Option<Type>,
    pub tags: Vec<String>,
    pub vars: Vec<(Type, String)>,
    pub name: String,
    pub ret_ty: Type,
    pub args: Vec<(Type, String)>,
    pub body: ASTFuncSTMT
}

// fn collect_scope<'a>(index: &mut usize, tokens: &'a [Token]) -> &'a[Token] {
//     let mut stack = 0;
//     let start = *index;
//     loop {
//         if tokens[*index].ty == TokenType::FancyOpen {
//             stack += 1;
//         } else if tokens[*index].ty == TokenType::FancyClose {
//             stack -= 1;
//             if stack <= 0 {
//                 break;
//             }
//         } else if tokens[*index].ty == TokenType::Semi {
//             if stack <= 0 {
//                 break;
//             }
//         }

//         *index += 1;
//     }

//     let end = *index;

//     *index += 1;

//     if tokens[start].ty == TokenType::FancyOpen {
//         return &tokens[start + 1..=end - 1];
//     } else {
//         return &tokens[start..=end];
//     }
// }

fn collect_scope<'a>(index: &mut usize, tokens: &'a [Token]) -> &'a [Token] {
    let mut stack = 0;
    let start = *index;
    let starts_with_brace = tokens[start].ty == TokenType::FancyOpen;
    let mut pending_ifs = 0;

    loop {
        let ty = &tokens[*index].ty;

        if stack == 0 {
            if *ty == TokenType::KeyIf {
                pending_ifs += 1;
            } else if *ty == TokenType::KeyElse {
                if pending_ifs > 0 {
                    pending_ifs -= 1;
                }
            }
        }

        if *ty == TokenType::FancyOpen {
            stack += 1;
        } else if *ty == TokenType::FancyClose {
            stack -= 1;
            if stack <= 0 {
                if starts_with_brace {
                    break;
                }
                let next_is_else = *index + 1 < tokens.len() && tokens[*index + 1].ty == TokenType::KeyElse;
                if !next_is_else || pending_ifs == 0 {
                    break;
                }
            }
        } else if *ty == TokenType::Semi {
            if stack <= 0 {
                if starts_with_brace {
                    break;
                }
                let next_is_else = *index + 1 < tokens.len() && tokens[*index + 1].ty == TokenType::KeyElse;
                if !next_is_else || pending_ifs == 0 {
                    break;
                }
            }
        }

        *index += 1;
    }

    let end = *index;
    *index += 1;

    if starts_with_brace {
        return &tokens[start + 1..=end - 1];
    } else {
        return &tokens[start..=end];
    }
}

fn parse_scope(pre_parser_outputs: &[PreParserOutput], tokens: &[Token]) -> (ASTFuncSTMT, Vec<(Type, String)>) {
    let mut body: Vec<(ASTFuncSTMT, Vec<(Type, String)>)> = Vec::new();

    let mut i = 0;
    while i < tokens.len() {
        match &tokens[i].ty {
            TokenType::FancyOpen => {
                body.push(parse_scope(pre_parser_outputs, collect_scope(&mut i, tokens)));
            }
            TokenType::KeyRet => {
                i += 1;
                if tokens[i].ty == TokenType::Semi {
                    body.push((ASTFuncSTMT::Ret(None), Vec::new()));
                    i += 1;
                } else {
                    body.push((ASTFuncSTMT::Ret(Some(parse_expr(&mut i, tokens, pre_parser_outputs).unwrap())), Vec::new()));
                    i += 1;
                }
            }
            TokenType::KeyVar => {
                i += 1;
                let is_mut = match &tokens[i].ty { TokenType::KeyMut => { i += 1; true } _ => { false }};
                let ty = Type::parse_type(&mut i, tokens).unwrap();
                let name = match &tokens[i].ty { TokenType::Name(name) => { name.to_string() } _ => { panic!("pre_parse: unknown func name expected Name got: {:#?}", tokens[i]) }};
                i += 1;

                if tokens[i].ty == TokenType::Semi {
                    body.push((ASTFuncSTMT::Var((ty.clone(), is_mut, name.clone(), None)), vec![(ty.clone(), name.clone())]));
                    i += 1;
                } else {
                    i += 1;
                    body.push((ASTFuncSTMT::Var((ty.clone(), is_mut, name.clone(), Some(parse_expr(&mut i, tokens, pre_parser_outputs).unwrap()))), vec![(ty.clone(), name)]));
                    i += 1;
                }

            }
            TokenType::KeyWhile => {
                i += 2;
                let expr = parse_expr(&mut i, tokens, pre_parser_outputs).unwrap();
                i += 1;
                let scope = parse_scope(pre_parser_outputs, collect_scope(&mut i, tokens));
                body.push((ASTFuncSTMT::While((expr, Box::new(scope.0))), scope.1));
            }
            TokenType::KeyIf => {
                i += 2;
                let expr = parse_expr(&mut i, tokens, pre_parser_outputs).unwrap();
                i += 1;
                let mut if_body = Box::new(parse_scope(pre_parser_outputs, collect_scope(&mut i, tokens)));
                
                if let Some(tiktok) = tokens.get(i) {
                    if tiktok.ty == TokenType::KeyElse {
                        i += 1;
                        let mut eescope = parse_scope(pre_parser_outputs, collect_scope(&mut i, tokens));
                        if_body.1.append(&mut eescope.1);
                        body.push((ASTFuncSTMT::If((expr, Box::new(if_body.0), Some(Box::new(eescope.0)))), if_body.1));
                    } else {
                        body.push((ASTFuncSTMT::If((expr, Box::new(if_body.0), None)), if_body.1));
                    }
                } else {
                    body.push((ASTFuncSTMT::If((expr, Box::new(if_body.0), None)), if_body.1));
                }
                
            }
            TokenType::KeyFor => {
                todo!("functionality not implemented: for");
            }
            TokenType::KeyBreak => {
                i += 2;
                body.push((ASTFuncSTMT::Break(), Vec::new()));
            }
            TokenType::KeyContinue => {
                i += 2;
                body.push((ASTFuncSTMT::Continue(), Vec::new()));
            }
            TokenType::Semi => {
                i += 1;
            }
            TokenType::CppBlock(code) => {
                body.push((ASTFuncSTMT::CppBlock(code.to_owned()), Vec::new()));
                i += 1;
            }
            TokenType::KeyMatch => {
                i += 2; // pomiń 'match' oraz '('
                let arg = parse_expr(&mut i, tokens, pre_parser_outputs).unwrap();
                i += 1; // pomiń ')'
                
                assert_eq!(tokens[i].ty, TokenType::FancyOpen, "expected '{{' after match(...)");
                i += 1; // pomiń '{' otwierający match
                // ... dalej pętla parsująca ramiona

                let mut outputs: Vec<(Option<(Type, String)>, Vec<(Type, String)>, (ASTFuncSTMT, Vec<(Type, String)>))> = Vec::new();
                while i < tokens.len() && tokens[i].ty != TokenType::FancyClose {
                    // Obsługa gałęzi `else() { ... }`
                    if tokens[i].ty == TokenType::KeyElse {
                        i += 1; // pomiń 'else'
                        if tokens[i].ty == TokenType::PrencOpen {
                            i += 2; // pomiń '(' i ')'
                        }
                        let branch_body = parse_scope(pre_parser_outputs, collect_scope(&mut i, tokens));
                        // Wstaw odpowiedni typ/nazwę dla else, zależnie jak reprezentujesz to w AST
                        outputs.push((None, Vec::new(), branch_body));
                        continue;
                    }

                    let bb_ty = Type::parse_type(&mut i, tokens).unwrap();
                    
                    // Pomiń '::' (upewnij się, że Type::parse_type nie zjadło już '::')
                    if tokens[i].ty == TokenType::DiColon { // dopasuj nazwę tokena '::'
                        i += 1;
                    }

                    let bb_name = match &tokens[i].ty {
                        TokenType::Name(name) => name.to_string(),
                        _ => panic!("match: expected variant Name, got: {:#?}", tokens[i]),
                    };
                    i += 1; // pomiń nazwę wariantu

                    // Parsowanie argumentów wariantu: (...)
                    assert_eq!(tokens[i].ty, TokenType::PrencOpen, "expected '(' after variant name");
                    i += 1; // wejdź do środka '('

                    let mut bb_args = Vec::new();
                    while tokens[i].ty != TokenType::PrencClose {
                        let arg_ty = Type::parse_type(&mut i, tokens).unwrap();
                        let ee_name = match &tokens[i].ty {
                            TokenType::Name(name) => name.to_string(),
                            _ => panic!("match: expected arg Name, got: {:#?}", tokens[i]),
                        };
                        i += 1; // pomiń nazwę argumentu
                        bb_args.push((arg_ty, ee_name));

                        if tokens[i].ty == TokenType::Comma {
                            i += 1;
                        }
                    }
                    i += 1; // pomiń ')' -> teraz tokens[i] wskazuje bezpośrednio na '{'

                    let branch_body = parse_scope(pre_parser_outputs, collect_scope(&mut i, tokens));
                    outputs.push((Some((bb_ty, bb_name)), bb_args, branch_body));
                }

                // Pomiń '}' zamykające całego matcha
                assert_eq!(tokens[i].ty, TokenType::FancyClose, "expected '}}' at end of match");
                i += 1;

                // Opcjonalnie: pomiń średnik po matchu, jeśli składnia go wymaga (`};`)
                if i < tokens.len() && tokens[i].ty == TokenType::Semi {
                    i += 1;
                }

                let mut match_branches = Vec::with_capacity(outputs.len());
                let mut match_vars = Vec::new();

                for (variant, branch_args, (branch_stmt, branch_vars)) in outputs {
                    match_vars.extend(branch_args.iter().cloned()); // jeśli argumenty z pattern matching też są zmiennymi funkcji
                    match_vars.extend(branch_vars);
                    match_branches.push((variant, branch_args, branch_stmt));
                }

                body.push((ASTFuncSTMT::Match((arg, match_branches)), match_vars));
            }
            _ => {
                let p1s = if let Some(gu) = tokens.get(i + 1) { Some(gu.ty.clone()) } else { None };
                if let Some(p1tok) = p1s {
                    if p1tok == TokenType::Set || p1tok == TokenType::AddSet || p1tok == TokenType::SubSet || p1tok == TokenType::MulSet || p1tok == TokenType::DivSet {
                        let name = match &tokens[i].ty { TokenType::Name(name) => { name.to_string() } _ => { panic!("pre_parse: unknown func name expected Name got: {:#?}", tokens[i]) }};
                        i += 1;

                        let compound_op = match tokens[i].ty {
                            TokenType::Set => None,
                            TokenType::AddSet => Some(ASTFuncEXPROperation::Add),
                            TokenType::SubSet => Some(ASTFuncEXPROperation::Sub),
                            TokenType::MulSet => Some(ASTFuncEXPROperation::Mul),
                            TokenType::DivSet => Some(ASTFuncEXPROperation::Div),
                            TokenType::StrAddSet => Some(ASTFuncEXPROperation::StrAdd),
                            _ => panic!("expected assignment operator got: {:#?}", tokens[i]),
                        };

                        i += 1;
                        let rhs = parse_expr(&mut i, tokens, pre_parser_outputs).unwrap();

                        let final_expr = match compound_op {
                            None => rhs,
                            Some(op) => ASTFuncEXPR::Operation((op, Box::new(ASTFuncEXPR::Indent(name.clone())), Box::new(rhs)))
                        };

                        body.push((ASTFuncSTMT::Set((name, final_expr)), Vec::new()));

                        if i >= tokens.len() || tokens[i].ty != TokenType::Semi {
                            panic!("expected ';' after assignment, got: {:#?}", tokens.get(i));
                        }
                        i += 1;
                    } else {
                        let expr = parse_expr(&mut i, tokens, pre_parser_outputs);
                        if let Ok(ex) = expr {
                            body.push((ASTFuncSTMT::Expr(Box::new(ex)), Vec::new()));
                        } else {
                            panic!("parse_scope: unexpected token got: {:#?}", tokens[i]);
                        }
                    }
                } else {
                    let expr = parse_expr(&mut i, tokens, pre_parser_outputs);
                    if let Ok(ex) = expr {
                        body.push((ASTFuncSTMT::Expr(Box::new(ex)), Vec::new()));
                    } else {
                        panic!("parse_scope: unexpected token got: {:#?}", tokens[i]);
                    }
                }                
            }
        }
    }

    let (funcs, params): (Vec<ASTFuncSTMT>, Vec<Vec<(Type, String)>>) = body.into_iter().unzip();
    let params2222: Vec<(Type, String)> = params.into_iter().flatten().collect();

    return (ASTFuncSTMT::Scope(funcs), params2222);
}

pub fn parse_func(pre_parser_outputs: &[PreParserOutput], func: &PreParserFunc) -> AST {
    let mut scopedata = parse_scope(pre_parser_outputs, &func.body);


    let mut vars = func.args.clone();
    vars.append(&mut scopedata.1);

    return AST::Func(ASTFunc { 
        name: func.name.to_owned(), 
        ret_ty: func.ret_ty.to_owned(), 
        args: func.args.to_owned(), 
        body: scopedata.0,
        public: func.public,
        owner: func.owner.clone(),
        implementation: func.implementation.clone(),
        tags: func.tags.clone(),
        vars
    });
}
