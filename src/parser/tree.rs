use crate::{lexer::{Token, TokenType}, parser::pre_parse::{PreParserFunc, PreParserOutput}, ty::Type};

#[derive(Debug, Clone)]
pub enum ASTFuncEXPROperation {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    StrAdd,
    LAnd,
    LOr,
    LXor,
    BAnd,
    BOr,
    BXor,
    Eq,
    Neq,
    Lt,
    Lte,
    Gt,
    Gte
}


#[derive(Debug, Clone)]
pub enum ASTFUNCEXPRPrefix {
    Negative,
    Not,
    Ref,
    RefMut,
    Deref
}

#[derive(Debug, Clone)]
pub enum ASTFuncEXPR {
    Operation((ASTFuncEXPROperation, Box<ASTFuncEXPR>, Box<ASTFuncEXPR>)),
    FuncCall((String, Option<Box<ASTFuncEXPR>>, Vec<ASTFuncEXPR>)),
    DotMember((String, Box<ASTFuncEXPR>)),
    Index((Box<ASTFuncEXPR>, Box<ASTFuncEXPR>)),
    Prefix((ASTFUNCEXPRPrefix, Box<ASTFuncEXPR>)),
    Range((bool, Box<ASTFuncEXPR>, Box<ASTFuncEXPR>)),
    TypeDicolon((Type, String)),
    OptionInit((Type, String, Vec<ASTFuncEXPR>)),
    StructInit((Type, Vec<(String, ASTFuncEXPR)>)),
    Tuple(Vec<ASTFuncEXPR>),
    Int(u64),
    Float(f64),
    Stringc(String),
    Bool(bool),
    Typec(Type),
    Indent(String)
}

// pub fn parse_expr(i: &mut usize, tokens: &[Token], pre_parser_outputs: &[PreParserOutput]) -> Result<ASTFuncEXPR, String> {
//     return Err("noooo".to_string());
// }   
pub fn parse_expr(
    i: &mut usize,
    tokens: &[Token],
    pre_parser_outputs: &[PreParserOutput],
) -> Result<ASTFuncEXPR, String> {
    let (expr, _is_str) = parse_expr_bp(i, tokens, pre_parser_outputs, 0)?;
    Ok(expr)
}

// ==========================================
// 2. PARSER PRATTA (RDZEŃ)
// Zwraca (Węzeł AST, bool informujący czy wyrażenie to String)
// ==========================================

fn parse_expr_bp(
    i: &mut usize,
    tokens: &[Token],
    pre_parser_outputs: &[PreParserOutput],
    min_bp: u8,
) -> Result<(ASTFuncEXPR, bool), String> {
    let (mut left_node, mut left_is_str) = parse_prefix(i, tokens, pre_parser_outputs)?;

    loop {
        let Some(op_tok) = peek(i, tokens) else {
            break;
        };

        let Some((l_bp, r_bp)) = get_infix_bp(&op_tok.ty) else {
            break;
        };

        if l_bp < min_bp {
            break;
        }

        let op_ty = op_tok.ty.clone();
        *i += 1;

        match op_ty {
            // A. Kropka: `obj.pole` LUB `obj.metoda(args...)`
            TokenType::Dot => {
                let member_tok = advance(i, tokens, "nazwy pola lub metody po '.'")?;
                let member_name = match member_tok.ty {
                    TokenType::Name(n) => n,
                    _ => {
                        return Err(format!(
                            "Po '.' oczekiwano nazwy, znaleziono:\n{:#?}",
                            member_tok
                        ))
                    }
                };

                if matches!(peek(i, tokens).map(|t| &t.ty), Some(TokenType::PrencOpen)) {
                    let (args, ret_ty) =
                        parse_call_args(&member_name, i, tokens, pre_parser_outputs)?;
                    left_node =
                        ASTFuncEXPR::FuncCall((member_name, Some(Box::new(left_node)), args));
                    left_is_str = ret_ty.as_ref().map(is_str_type).unwrap_or(false);
                } else {
                    left_is_str = is_field_str(pre_parser_outputs, &member_name);
                    left_node = ASTFuncEXPR::DotMember((member_name, Box::new(left_node)));
                }
            }

            // B. Indeks tablicy: `arr[idx]`
            TokenType::CubeOpen => {
                let (idx_node, _) = parse_expr_bp(i, tokens, pre_parser_outputs, 0)?;
                expect_token(i, tokens, TokenType::CubeClose)?;

                left_node = ASTFuncEXPR::Index((Box::new(left_node), Box::new(idx_node)));
                left_is_str = false;
            }

            // C. Operator `..` (StrAdd lub Range) oraz `..=` (Range inclusive)
            TokenType::StrAdd => {
                let is_inclusive =
                    if matches!(peek(i, tokens).map(|t| &t.ty), Some(TokenType::Set)) {
                        *i += 1;
                        true
                    } else {
                        false
                    };

                let (right_node, right_is_str) = parse_expr_bp(i, tokens, pre_parser_outputs, r_bp)?;

                if is_inclusive {
                    left_node =
                        ASTFuncEXPR::Range((true, Box::new(left_node), Box::new(right_node)));
                    left_is_str = false;
                } else if left_is_str || right_is_str {
                    left_node = ASTFuncEXPR::Operation((
                        ASTFuncEXPROperation::StrAdd,
                        Box::new(left_node),
                        Box::new(right_node),
                    ));
                    left_is_str = true;
                } else {
                    left_node =
                        ASTFuncEXPR::Range((false, Box::new(left_node), Box::new(right_node)));
                    left_is_str = false;
                }
            }

            // D. Standardowe operatory binarne
            _ => {
                let bin_op = token_to_binop(&op_ty)?;
                let (right_node, _) = parse_expr_bp(i, tokens, pre_parser_outputs, r_bp)?;

                left_node = ASTFuncEXPR::Operation((
                    bin_op,
                    Box::new(left_node),
                    Box::new(right_node),
                ));
                left_is_str = false;
            }
        }
    }

    Ok((left_node, left_is_str))
}

// ==========================================
// 3. PARSOWANIE LIŚCI I PREFIKSÓW
// ==========================================

fn parse_prefix(
    i: &mut usize,
    tokens: &[Token],
    pre_parser_outputs: &[PreParserOutput],
) -> Result<(ASTFuncEXPR, bool), String> {
    // 1. Spekulatywne sprawdzenie `Typ::Członek` LUB `Typ { pole: wartosc, ... }`
    let mut tmp_i = *i;
    if let Ok(parsed_type) = Type::parse_type(&mut tmp_i, tokens) {
        // Przypadek A: `Typ::Członek` lub `Typ::Wariant { ... }`
        if matches!(peek(&tmp_i, tokens).map(|t| &t.ty), Some(TokenType::DiColon)) {
            *i = tmp_i + 1; // zatwierdzamy typ i przeskakujemy `::`

            let member_tok = advance(i, tokens, "nazwy po '::'")?;
            let member_name = match member_tok.ty {
                TokenType::Name(n) => n,
                _ => {
                    return Err(format!(
                        "Po '::' oczekiwano nazwy, znaleziono:\n{:#?}",
                        member_tok
                    ))
                }
            };

            // Jeśli po `Typ::Wariant` pojawia się `{ ... }`, parsujemy argumenty wewnątrz klamer
            if matches!(peek(i, tokens).map(|t| &t.ty), Some(TokenType::FancyOpen)) {
                *i += 1; // pomiń '{'
                let mut fields = Vec::new();

                while !matches!(peek(i, tokens).map(|t| &t.ty), Some(TokenType::FancyClose) | None) {
                    let (expr, _) = parse_expr_bp(i, tokens, pre_parser_outputs, 0)?;
                    fields.push(expr);

                    if matches!(peek(i, tokens).map(|t| &t.ty), Some(TokenType::Comma)) {
                        *i += 1;
                    } else {
                        break;
                    }
                }

                expect_token(i, tokens, TokenType::FancyClose)?;
                return Ok((
                    ASTFuncEXPR::OptionInit((parsed_type, member_name, fields)),
                    false,
                ));
            }

            return Ok((ASTFuncEXPR::TypeDicolon((parsed_type, member_name)), false));
        }

        // Przypadek B: Inicjalizacja struktury `Typ { pole: wartosc, ... }`
        if matches!(peek(&tmp_i, tokens).map(|t| &t.ty), Some(TokenType::FancyOpen)) {
            *i = tmp_i + 1; // zatwierdzamy typ i przeskakujemy '{'
            let mut fields = Vec::new();

            while !matches!(peek(i, tokens).map(|t| &t.ty), Some(TokenType::FancyClose) | None) {
                let field_tok = advance(i, tokens, "nazwy pola struktury")?;
                let field_name = match field_tok.ty {
                    TokenType::Name(n) => n,
                    _ => {
                        return Err(format!(
                            "Oczekiwano nazwy pola struktury, znaleziono:\n{:#?}",
                            field_tok
                        ))
                    }
                };

                // UWAGA: Jeśli pojedynczy dwukropek `:` ma u Ciebie inną nazwę niż `TokenType::Colon`, podmień ją tutaj
                expect_token(i, tokens, TokenType::Colon)?;

                let (expr, _) = parse_expr_bp(i, tokens, pre_parser_outputs, 0)?;
                fields.push((field_name, expr));

                if matches!(peek(i, tokens).map(|t| &t.ty), Some(TokenType::Comma)) {
                    *i += 1;
                } else {
                    break;
                }
            }

            expect_token(i, tokens, TokenType::FancyClose)?;
            return Ok((ASTFuncEXPR::StructInit((parsed_type, fields)), false));
        }
    }

    // 2. Standardowe parsowanie liści i prefiksów
    let tok = advance(i, tokens, "wyrażenia")?;

    match tok.ty {
        TokenType::Int(v) => Ok((ASTFuncEXPR::Int(v as u64), false)),
        TokenType::Float(v) => Ok((ASTFuncEXPR::Float(v), false)),
        TokenType::String(s) => Ok((ASTFuncEXPR::Stringc(s), true)),
        TokenType::Bool(b) => Ok((ASTFuncEXPR::Bool(b), false)),

        // Nazwa zmiennej LUB wywołanie funkcji
        TokenType::Name(name) => {
            if matches!(peek(i, tokens).map(|t| &t.ty), Some(TokenType::PrencOpen)) {
                let (args, ret_ty) = parse_call_args(&name, i, tokens, pre_parser_outputs)?;
                let is_str = ret_ty.as_ref().map(is_str_type).unwrap_or(false);
                Ok((ASTFuncEXPR::FuncCall((name, None, args)), is_str))
            } else {
                Ok((ASTFuncEXPR::Indent(name), false))
            }
        }

        // Operatory unarne (-x, !x)
        TokenType::Sub => {
            let (expr, _) = parse_expr_bp(i, tokens, pre_parser_outputs, 115)?;
            Ok((
                ASTFuncEXPR::Prefix((ASTFUNCEXPRPrefix::Negative, Box::new(expr))),
                false,
            ))
        }
        TokenType::Not => {
            let (expr, _) = parse_expr_bp(i, tokens, pre_parser_outputs, 115)?;
            Ok((
                ASTFuncEXPR::Prefix((ASTFUNCEXPRPrefix::Not, Box::new(expr))),
                false,
            ))
        }

        // Referencja &x lub &mut x
        TokenType::BAnd => {
            let is_mut = matches!(peek(i, tokens).map(|t| &t.ty), Some(TokenType::KeyMut));
            if is_mut {
                *i += 1; // pomiń 'mut'
            }
            let (expr, _) = parse_expr_bp(i, tokens, pre_parser_outputs, 115)?;
            let prefix_op = if is_mut {
                ASTFUNCEXPRPrefix::RefMut
            } else {
                ASTFUNCEXPRPrefix::Ref
            };
            Ok((ASTFuncEXPR::Prefix((prefix_op, Box::new(expr))), false))
        }

        // Dereferencja *x
        TokenType::Mul => {
            let (expr, _) = parse_expr_bp(i, tokens, pre_parser_outputs, 115)?;
            Ok((
                ASTFuncEXPR::Prefix((ASTFUNCEXPRPrefix::Deref, Box::new(expr))),
                false,
            ))
        }

        // Nawiasy `( ... )` – pojedyncze wyrażenie LUB krotka `(a, b, ...)`
        TokenType::PrencOpen => {
            // Obsługa pustej krotki `()`
            if matches!(peek(i, tokens).map(|t| &t.ty), Some(TokenType::PrencClose)) {
                *i += 1;
                return Ok((ASTFuncEXPR::Tuple(Vec::new()), false));
            }

            let (first_expr, first_is_str) = parse_expr_bp(i, tokens, pre_parser_outputs, 0)?;

            // Jeśli po pierwszym wyrażeniu jest przecinek -> parsujemy krotkę
            if matches!(peek(i, tokens).map(|t| &t.ty), Some(TokenType::Comma)) {
                let mut elements = vec![first_expr];

                while matches!(peek(i, tokens).map(|t| &t.ty), Some(TokenType::Comma)) {
                    *i += 1; // pomiń ','

                    // Pozwól na opcjonalny przecinek na końcu np. `(a, b,)`
                    if matches!(peek(i, tokens).map(|t| &t.ty), Some(TokenType::PrencClose)) {
                        break;
                    }

                    let (next_expr, _) = parse_expr_bp(i, tokens, pre_parser_outputs, 0)?;
                    elements.push(next_expr);
                }

                expect_token(i, tokens, TokenType::PrencClose)?;
                Ok((ASTFuncEXPR::Tuple(elements), false))
            } else {
                // Brak przecinka -> zwykłe nawiasy grupujące `(expr)`
                expect_token(i, tokens, TokenType::PrencClose)?;
                Ok((first_expr, first_is_str))
            }
        }

        _ => Err(format!("Nieoczekiwany token w wyrażeniu:\n{:#?}", tok)),
    }
}

// ==========================================
// 4. PARSOWANIE ARGUMENTÓW FUNKCJI
// ==========================================

fn parse_call_args(
    func_name: &str,
    i: &mut usize,
    tokens: &[Token],
    pre_parser_outputs: &[PreParserOutput],
) -> Result<(Vec<ASTFuncEXPR>, Option<Type>), String> {
    expect_token(i, tokens, TokenType::PrencOpen)?;

    let sig = find_func_sig(pre_parser_outputs, func_name);
    let mut args = Vec::new();
    let mut arg_idx = 0;

    if !matches!(peek(i, tokens).map(|t| &t.ty), Some(TokenType::PrencClose)) {
        loop {
            // Sprawdzamy w sygnaturze funkcji, czy parametr na pozycji `arg_idx` jest meta-typem (np. `type` / `Type`)
            let expects_type = sig
                .and_then(|s| s.args.get(arg_idx))
                .map(|(param_ty, _)| is_meta_type(param_ty)) // Jeśli s.args to Vec<Type>, użyj: .map(is_meta_type)
                .unwrap_or(false);

            if expects_type {
                let parsed_type = Type::parse_type(i, tokens)?;
                args.push(ASTFuncEXPR::Typec(parsed_type));
            } else {
                let (arg_expr, _) = parse_expr_bp(i, tokens, pre_parser_outputs, 0)?;
                args.push(arg_expr);
            }

            arg_idx += 1;

            if matches!(peek(i, tokens).map(|t| &t.ty), Some(TokenType::Comma)) {
                *i += 1;
            } else {
                break;
            }
        }
    }

    expect_token(i, tokens, TokenType::PrencClose)?;
    let ret_ty = sig.map(|s| s.ret_ty.clone());
    Ok((args, ret_ty))
}

// ==========================================
// 5. POMOCNICY DLA `pre_parser_outputs` I `Type`
// ==========================================

fn find_func_sig<'a>(
    pre_parser_outputs: &'a [PreParserOutput],
    func_name: &str,
) -> Option<&'a PreParserFunc> {
    pre_parser_outputs.iter().find_map(|item| match item {
        PreParserOutput::Func(f) if f.name == func_name => Some(f),
        _ => None,
    })
}

fn is_field_str(pre_parser_outputs: &[PreParserOutput], field_name: &str) -> bool {
    pre_parser_outputs.iter().any(|item| match item {
        PreParserOutput::Struct((_, _, fields)) => fields
            .iter()
            .any(|(ty, fname)| fname == field_name && is_str_type(ty)),
        _ => false,
    })
}

fn is_str_type(ty: &Type) -> bool {
    let dbg = format!("{:?}", ty);
    dbg.contains("Str") || dbg.contains("str") || dbg.contains("String")
}

fn is_meta_type(ty: &Type) -> bool {
    ty.element == "type" || ty.element == "Type"
}

// ==========================================
// 6. FUNKCJE POMOCNICZE I TABELA PRIORYTETÓW
// ==========================================

fn peek<'a>(i: &usize, tokens: &'a [Token]) -> Option<&'a Token> {
    tokens.get(*i)
}

fn advance(i: &mut usize, tokens: &[Token], expected_desc: &str) -> Result<Token, String> {
    if let Some(tok) = tokens.get(*i) {
        *i += 1;
        Ok(tok.clone())
    } else {
        Err(format!(
            "Nieoczekiwany koniec pliku, oczekiwano {}",
            expected_desc
        ))
    }
}

fn expect_token(i: &mut usize, tokens: &[Token], expected: TokenType) -> Result<(), String> {
    match peek(i, tokens) {
        Some(tok) if tok.ty == expected => {
            *i += 1;
            Ok(())
        }
        Some(tok) => Err(format!(
            "Oczekiwano {:?}, znaleziono:\n{:#?}",
            expected, tok
        )),
        None => Err(format!(
            "Nieoczekiwany koniec pliku, oczekiwano {:?}",
            expected
        )),
    }
}

fn get_infix_bp(ty: &TokenType) -> Option<(u8, u8)> {
    match ty {
        TokenType::StrAdd                                   => Some((10, 11)),   // .. oraz ..=
        TokenType::Or                                       => Some((20, 21)),   // ||
        TokenType::Xor                                      => Some((30, 31)),   // ^^
        TokenType::And                                      => Some((40, 41)),   // &&
        TokenType::BOr                                      => Some((50, 51)),   // |
        TokenType::BXor                                     => Some((60, 61)),   // ^
        TokenType::BAnd                                     => Some((70, 71)),   // &
        TokenType::Eql | TokenType::NEql                    => Some((80, 81)),   // == !=
        TokenType::ArrowOpen | TokenType::ArrowClose
        | TokenType::LOE | TokenType::GOE                   => Some((90, 91)),   // < > <= >=
        TokenType::Add | TokenType::Sub                     => Some((100, 101)), // + -
        TokenType::Mul | TokenType::Div | TokenType::Modulo => Some((110, 111)), // * / %
        TokenType::Dot | TokenType::CubeOpen                => Some((120, 121)), // . oraz []
        _ => None,
    }
}

fn token_to_binop(ty: &TokenType) -> Result<ASTFuncEXPROperation, String> {
    match ty {
        TokenType::Add        => Ok(ASTFuncEXPROperation::Add),
        TokenType::Sub        => Ok(ASTFuncEXPROperation::Sub),
        TokenType::Mul        => Ok(ASTFuncEXPROperation::Mul),
        TokenType::Div        => Ok(ASTFuncEXPROperation::Div),
        TokenType::Modulo     => Ok(ASTFuncEXPROperation::Mod),
        TokenType::And        => Ok(ASTFuncEXPROperation::LAnd),
        TokenType::Or         => Ok(ASTFuncEXPROperation::LOr),
        TokenType::Xor        => Ok(ASTFuncEXPROperation::LXor),
        TokenType::BAnd       => Ok(ASTFuncEXPROperation::BAnd),
        TokenType::BOr        => Ok(ASTFuncEXPROperation::BOr),
        TokenType::BXor       => Ok(ASTFuncEXPROperation::BXor),
        TokenType::Eql        => Ok(ASTFuncEXPROperation::Eq),
        TokenType::NEql       => Ok(ASTFuncEXPROperation::Neq),
        TokenType::ArrowOpen  => Ok(ASTFuncEXPROperation::Lt),
        TokenType::LOE        => Ok(ASTFuncEXPROperation::Lte),
        TokenType::ArrowClose => Ok(ASTFuncEXPROperation::Gt),
        TokenType::GOE        => Ok(ASTFuncEXPROperation::Gte),
        _ => Err(format!("Nieoczekiwany operator binarny: {:?}", ty)),
    }
}