use crate::lexer::*;


#[derive(Debug, PartialEq, Clone)]
pub struct Type {
    pub element: String,
    pub templating: Vec<Type>,
    pub pointer_depth: usize,
    pub is_ref: bool,
    pub is_mut: bool,
    pub template: bool
}

impl Type {
    pub fn parse_type(i: &mut usize, tokens: &[Token]) -> Result<Self, String> {
        if *i >= tokens.len() || tokens[*i].ty == TokenType::EOF {
            return Err("unexpected EOF".to_string());
        }

        // <-- NOWE: obsługa &T oraz &mut T na początku typu
        if tokens[*i].ty == TokenType::BAnd {
            *i += 1;
            let mut is_mut = false;

            if *i < tokens.len() && tokens[*i].ty == TokenType::KeyMut {
                is_mut = true;
                *i += 1;
            }

            let mut inner = Self::parse_type(i, tokens)?;
            inner.is_ref = true;
            inner.is_mut = is_mut;
            return Ok(inner);
        }

        let mut parsed_type = match &tokens[*i].ty {
            TokenType::PrencOpen => {
                *i += 1;
                let mut inner_types = Vec::new();

                if *i < tokens.len() && tokens[*i].ty == TokenType::PrencClose {
                    *i += 1;
                    Type {
                        element: "()".to_string(),
                        templating: inner_types,
                        pointer_depth: 0,
                        is_ref: false,
                        is_mut: false,
                        template: false
                    }
                } else {
                    loop {
                        let inner = Self::parse_type(i, tokens)?;
                        inner_types.push(inner);

                        if *i >= tokens.len() || tokens[*i].ty == TokenType::EOF {
                            return Err("expected ')' or ',' in tuple type, found EOF".to_string());
                        }

                        match &tokens[*i].ty {
                            TokenType::Comma => {
                                *i += 1;
                                if *i < tokens.len() && tokens[*i].ty == TokenType::PrencClose {
                                    *i += 1;
                                    break;
                                }
                            }
                            TokenType::PrencClose => {
                                *i += 1;
                                break;
                            }
                            _ => {
                                return Err(format!(
                                    "expected ')' or ',' in tuple type at line: {}",
                                    tokens[*i].line
                                ));
                            }
                        }
                    }

                    Self {
                        element: "()".to_string(),
                        templating: inner_types,
                        pointer_depth: 0,
                        is_ref: false,
                        is_mut: false,
                        template: false
                    }
                }
            }
            TokenType::Dollar => {
                *i += 1;
                if *i >= tokens.len() {
                    return Err("unexpected EOF after '$'".to_string());
                }

                let element = match &tokens[*i].ty {
                    TokenType::Name(name) => {
                        *i += 1;
                        name.clone()
                    }
                    _ => {
                        return Err(format!(
                            "expected template parameter name after '$' at line: {}",
                            tokens[*i].line
                        ));
                    }
                };

                Self {
                    element,
                    templating: Vec::new(),
                    pointer_depth: 0,
                    is_ref: false,
                    is_mut: false,
                    template: true,
                }
            }
            TokenType::Name(name) => {
                let element = name.clone();
                *i += 1;

                let mut templating = Vec::new();

                if *i < tokens.len() && tokens[*i].ty == TokenType::ArrowOpen {
                    *i += 1;

                    loop {
                        let param = Self::parse_type(i, tokens)?;
                        templating.push(param);

                        if *i >= tokens.len() || tokens[*i].ty == TokenType::EOF {
                            return Err("expected '>' or ',' in template, found EOF".to_string());
                        }

                        match &tokens[*i].ty {
                            TokenType::Comma => {
                                *i += 1;
                                if *i < tokens.len() && tokens[*i].ty == TokenType::ArrowClose {
                                    *i += 1;
                                    break;
                                }
                            }
                            TokenType::ArrowClose => {
                                *i += 1;
                                break;
                            }
                            _ => {
                                return Err(format!(
                                    "expected '>' or ',' in template at line: {}",
                                    tokens[*i].line
                                ));
                            }
                        }
                    }
                }

                Self {
                    element,
                    templating,
                    pointer_depth: 0,
                    is_ref: false,
                    is_mut: false,
                    template: false
                }
            }

            TokenType::Int(n) => {
                let element = n.to_string();
                *i += 1;
                Type {
                    element,
                    templating: Vec::new(),
                    pointer_depth: 0,
                    is_ref: false,
                    is_mut: false,
                    template: false
                }
            }

            _ => {
                return Err(format!(
                    "unexpected token while parsing type at line: {:#?}",
                    tokens[*i]
                ));
            }
        };

        while *i < tokens.len() && tokens[*i].ty == TokenType::Mul {
            parsed_type.pointer_depth += 1;
            *i += 1;
        }

        return Ok(parsed_type);
    }
}