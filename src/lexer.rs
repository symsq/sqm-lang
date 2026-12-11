use regex::Regex;

#[derive(Debug, PartialEq, Clone)]
pub enum TokenType {
    Whitespace,
    Comment,
    InlineComment,
    EOF,
    String(String),
    Name(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    CppBlock(String),
    PrencOpen, // (
    PrencClose, // )
    FancyOpen, // {
    FancyClose, // }
    CubeOpen, // [
    CubeClose, // ]
    ArrowOpen, // <
    ArrowClose, // >
    Semi, // ;
    Dollar, // $
    Dot, // .
    Comma, // ,
    DiColon, // ::
    Colon, // :
    Set, // =
    Eql, // ==
    NEql, // !=
    GOE, // >=
    LOE, // <=
    Modulo, // %
    Add, // +
    Sub, // -
    Div, // /
    Mul, // *
    StrAdd, // ..
    AddSet, // +=
    SubSet, // -=
    DivSet, // /=
    MulSet, // *=
    StrAddSet, // .=
    Or, // ||
    And, // &&
    Xor, // ^^
    BOr, // |
    BAnd, // &
    BXor, // ^
    Not, // !

    KeyFunc,
    KeyRet,
    KeyVar,
    KeyWhile,
    KeyIf,
    KeyElse,
    KeyFor,
    KeyStruct,
    KeyClass,
    KeyMatch,
    KeyImpl,
    KeyMut,
    KeyBreak,
    KeyContinue,
    KeyPub,
    KeyDelete,
    KeyEnum,
    KeyOption,
    KeyUse
}

#[derive(Debug, PartialEq, Clone)]
pub struct Token {
    pub ty: TokenType,
    pub line: usize,
    pub char: usize,
    pub file: String
}

fn update_position(text: &str, line: &mut usize, char: &mut usize) {
    for ch in text.chars() {
        if ch == '\n' {
            *line += 1;
            *char = 1;
        } else {
            *char += 1;
        }
    }
}

pub fn tokenize(code: &str, file: &str) -> Result<Vec<Token>, String> {
    let cpp_prefix_re = Regex::new(r"^__cpp\s*\{").unwrap();

    let rules: Vec<(Regex, Box<dyn Fn(&str) -> TokenType>)> = vec![
        (
            Regex::new(r"^\s+").unwrap(),
            Box::new(|_| TokenType::Whitespace)
        ),
        (
            Regex::new(r"^//[^\n]*").unwrap(),
            Box::new(|_| TokenType::Comment)
        ),
        (
            Regex::new(r"^/\*[\s\S]*?\*/").unwrap(),
            Box::new(|_| TokenType::InlineComment)
        ),
        (
            Regex::new(r#"^"([^"\\]|\\.)*""#).unwrap(),
            Box::new(|text| {
                let inside = &text[1..text.len() - 1];
                TokenType::String(inside.to_string())
            })
        ),
        (
            Regex::new(r"^\d+\.\d+").unwrap(),
            Box::new(|val| {
                let n = val.parse::<f64>().unwrap();
                TokenType::Float(n)
            })
        ),
        (
            Regex::new(r"^\d+").unwrap(),
            Box::new(|val| {
                let n = val.parse::<i64>().unwrap();
                TokenType::Int(n)
            })
        ),

        ( Regex::new(r"^func\b").unwrap(), Box::new(|_| TokenType::KeyFunc) ),
        ( Regex::new(r"^var\b").unwrap(), Box::new(|_| TokenType::KeyVar) ),
        ( Regex::new(r"^impl\b").unwrap(), Box::new(|_| TokenType::KeyImpl) ),
        ( Regex::new(r"^while\b").unwrap(), Box::new(|_| TokenType::KeyWhile) ),
        ( Regex::new(r"^if\b").unwrap(), Box::new(|_| TokenType::KeyIf) ),
        ( Regex::new(r"^else\b").unwrap(), Box::new(|_| TokenType::KeyElse) ),
        ( Regex::new(r"^ret\b").unwrap(), Box::new(|_| TokenType::KeyRet) ),
        ( Regex::new(r"^for\b").unwrap(), Box::new(|_| TokenType::KeyFor) ),
        ( Regex::new(r"^struct\b").unwrap(), Box::new(|_| TokenType::KeyStruct) ),
        ( Regex::new(r"^class\b").unwrap(), Box::new(|_| TokenType::KeyClass) ),
        ( Regex::new(r"^match\b").unwrap(), Box::new(|_| TokenType::KeyMatch) ),
        ( Regex::new(r"^mut\b").unwrap(), Box::new(|_| TokenType::KeyMut) ),
        ( Regex::new(r"^break\b").unwrap(), Box::new(|_| TokenType::KeyBreak) ),
        ( Regex::new(r"^continue\b").unwrap(), Box::new(|_| TokenType::KeyContinue) ),
        ( Regex::new(r"^pub\b").unwrap(), Box::new(|_| TokenType::KeyPub) ),
        ( Regex::new(r"^delete\b").unwrap(), Box::new(|_| TokenType::KeyDelete) ),
        ( Regex::new(r"^enum\b").unwrap(), Box::new(|_| TokenType::KeyEnum) ),
        ( Regex::new(r"^option\b").unwrap(), Box::new(|_| TokenType::KeyOption) ),
        ( Regex::new(r"^use\b").unwrap(), Box::new(|_| TokenType::KeyUse) ),

        ( Regex::new(r"^true\b").unwrap(), Box::new(|_| TokenType::Bool(true)) ),    
        ( Regex::new(r"^false\b").unwrap(), Box::new(|_| TokenType::Bool(false)) ),
                
        ( Regex::new(r"^==").unwrap(), Box::new(|_| TokenType::Eql) ),
        ( Regex::new(r"^!=").unwrap(), Box::new(|_| TokenType::NEql) ),
        ( Regex::new(r"^>=").unwrap(), Box::new(|_| TokenType::GOE) ),
        ( Regex::new(r"^<=").unwrap(), Box::new(|_| TokenType::LOE) ),

        ( Regex::new(r"^\(").unwrap(), Box::new(|_| TokenType::PrencOpen) ),
        ( Regex::new(r"^\)").unwrap(), Box::new(|_| TokenType::PrencClose) ),
        ( Regex::new(r"^\{").unwrap(), Box::new(|_| TokenType::FancyOpen) ),
        ( Regex::new(r"^\}").unwrap(), Box::new(|_| TokenType::FancyClose) ),
        ( Regex::new(r"^\[").unwrap(), Box::new(|_| TokenType::CubeOpen) ),
        ( Regex::new(r"^\]").unwrap(), Box::new(|_| TokenType::CubeClose) ),
        ( Regex::new(r"^<").unwrap(), Box::new(|_| TokenType::ArrowOpen) ),
        ( Regex::new(r"^>").unwrap(), Box::new(|_| TokenType::ArrowClose) ),
        
        ( Regex::new(r"^\+=").unwrap(), Box::new(|_| TokenType::AddSet) ),
        ( Regex::new(r"^-=").unwrap(), Box::new(|_| TokenType::SubSet) ),
        ( Regex::new(r"^/=").unwrap(), Box::new(|_| TokenType::DivSet) ),
        ( Regex::new(r"^\*=").unwrap(), Box::new(|_| TokenType::MulSet) ),
        ( Regex::new(r"^\.=").unwrap(), Box::new(|_| TokenType::StrAddSet) ),

        ( Regex::new(r"^%").unwrap(), Box::new(|_| TokenType::Modulo) ),
        ( Regex::new(r"^\+").unwrap(), Box::new(|_| TokenType::Add) ),
        ( Regex::new(r"^-").unwrap(), Box::new(|_| TokenType::Sub) ),
        ( Regex::new(r"^/").unwrap(), Box::new(|_| TokenType::Div) ),
        ( Regex::new(r"^\*").unwrap(), Box::new(|_| TokenType::Mul) ),
        ( Regex::new(r"^\.\.").unwrap(), Box::new(|_| TokenType::StrAdd) ),

        ( Regex::new(r"^::").unwrap(), Box::new(|_| TokenType::DiColon) ),
        ( Regex::new(r"^:").unwrap(), Box::new(|_| TokenType::Colon) ),
        ( Regex::new(r"^\.").unwrap(), Box::new(|_| TokenType::Dot) ),
        ( Regex::new(r"^,").unwrap(), Box::new(|_| TokenType::Comma) ),

        ( Regex::new(r"^\|\|").unwrap(), Box::new(|_| TokenType::Or) ),
        ( Regex::new(r"^&&").unwrap(), Box::new(|_| TokenType::And) ),
        ( Regex::new(r"^\^\^").unwrap(), Box::new(|_| TokenType::Xor) ),
        ( Regex::new(r"^\|").unwrap(), Box::new(|_| TokenType::BOr) ),
        ( Regex::new(r"^&").unwrap(), Box::new(|_| TokenType::BAnd) ),
        ( Regex::new(r"^\^").unwrap(), Box::new(|_| TokenType::BXor) ),
        ( Regex::new(r"^!").unwrap(), Box::new(|_| TokenType::Not) ),

        ( Regex::new(r"^=").unwrap(), Box::new(|_| TokenType::Set) ),

        ( Regex::new(r"^$").unwrap(), Box::new(|_| TokenType::Dollar) ),
        ( Regex::new(r"^;").unwrap(), Box::new(|_| TokenType::Semi) ),
        
        (
            Regex::new(r"^[a-zA-Z_]\w*\b").unwrap(),
            Box::new(|name| TokenType::Name(name.to_string())),
        ),
    ];

    let mut tokens = Vec::new();
    let mut cursor = code;
    let mut line: usize = 1;
    let mut char: usize = 1;

    while !cursor.is_empty() {
        if let Some(m) = cpp_prefix_re.find(cursor) {
            let token_line = line;
            let token_char = char;

            let body_start = m.end();
            let remainder = &cursor[body_start..];

            let mut depth = 1;
            let mut byte_idx = 0;
            let bytes = remainder.as_bytes();
            let mut in_str = false;
            let mut in_char = false; // <-- NOWE: literały znakowe '...'
            let mut in_line_comm = false;
            let mut in_block_comm = false;

            while byte_idx < bytes.len() && depth > 0 {
                let b = bytes[byte_idx];
                let next = bytes.get(byte_idx + 1).copied();

                if in_str {
                    if b == b'\\' {
                        byte_idx += 2;
                        continue;
                    }
                    if b == b'"' {
                        in_str = false;
                    }
                } else if in_char {
                    if b == b'\\' {
                        byte_idx += 2;
                        continue;
                    }
                    if b == b'\'' {
                        in_char = false;
                    }
                } else if in_line_comm {
                    if b == b'\n' {
                        in_line_comm = false;
                    }
                } else if in_block_comm {
                    if b == b'*' && next == Some(b'/') {
                        in_block_comm = false;
                        byte_idx += 2;
                        continue;
                    }
                } else {
                    // <-- NOWE: obsługa C++ raw string R"delim(...)delim"
                    if b == b'R' && next == Some(b'"') {
                        byte_idx += 2; // przeskakujemy R"
                        let delim_start = byte_idx;
                        while byte_idx < bytes.len() && bytes[byte_idx] != b'(' {
                            byte_idx += 1;
                        }
                        let delim = &bytes[delim_start..byte_idx];
                        if byte_idx < bytes.len() {
                            byte_idx += 1; // przeskakujemy '('
                        }
                        // Szukamy zamknięcia: )delim"
                        while byte_idx < bytes.len() {
                            if bytes[byte_idx] == b')' {
                                let after_paren = byte_idx + 1;
                                let end_delim = after_paren + delim.len();
                                if end_delim < bytes.len()
                                    && &bytes[after_paren..end_delim] == delim
                                    && bytes[end_delim] == b'"'
                                {
                                    byte_idx = end_delim + 1;
                                    break;
                                }
                            }
                            byte_idx += 1;
                        }
                        continue;
                    } else if b == b'"' {
                        in_str = true;
                    } else if b == b'\'' {
                        in_char = true;
                    } else if b == b'/' && next == Some(b'/') {
                        in_line_comm = true;
                        byte_idx += 2;
                        continue;
                    } else if b == b'/' && next == Some(b'*') {
                        in_block_comm = true;
                        byte_idx += 2;
                        continue;
                    } else if b == b'{' {
                        depth += 1;
                    } else if b == b'}' {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                }
                byte_idx += 1;
            }

            if depth != 0 {
                return Err(format!("unclosed cpp block line: {line} char: {char}"));
            }

            let full_cpp_chunk = &cursor[..body_start + byte_idx + 1];
            let cpp_code = &remainder[..byte_idx];

            tokens.push(Token {
                ty: TokenType::CppBlock(cpp_code.trim().replace("\r", "").to_string()),
                line: token_line,
                char: token_char,
                file: file.to_string()
            });

            update_position(full_cpp_chunk, &mut line, &mut char);
            cursor = &cursor[full_cpp_chunk.len()..];
            continue;
        }

        let mut matched = false;

        for (pattern, constructor) in &rules {
            if let Some(m) = pattern.find(cursor) {
                let matched_text = m.as_str();
                let token_type = constructor(matched_text);

                if token_type != TokenType::Whitespace && 
                    token_type != TokenType::Comment && 
                    token_type != TokenType::InlineComment {
                    tokens.push(Token {
                        ty: token_type,
                        line,
                        char,
                        file: file.to_string()
                    });
                }

                update_position(matched_text, &mut line, &mut char);

                cursor = &cursor[m.end()..];
                matched = true;
                break;
            }
        }

        if !matched {
            let next_char = cursor.chars().next().unwrap();
            return Err(format!("unexpected char: '{next_char}' line: {line} char: {char} file: {file}"));
        }
    }

    return Ok(tokens);
}