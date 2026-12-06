use crate::{parser::{parse_func::{ASTFunc, parse_func}, pre_parse::PreParserOutput}, ty::Type};

pub mod pre_parse;
pub mod parse_func;
pub mod tree;

#[derive(Debug)]
pub enum AST {
    CppBlock(String),
    Func(ASTFunc),
    Enum((bool, String, Type, Vec<(String, Option<i64>)>)),
    Option((bool, String, Vec<(Type, String)>)),
    Struct((bool, String, Vec<(Type, String)>))
}

pub fn parse(pre_parser_outputs: Vec<PreParserOutput>) -> Vec<AST> {
    let mut output = Vec::with_capacity(pre_parser_outputs.len());
    
    for element in pre_parser_outputs.iter() {
        match element {
            PreParserOutput::CppBlock(code) => {
                output.push(AST::CppBlock(code.to_owned()));
            }
            PreParserOutput::Func(func) => {
                output.push(parse_func(&pre_parser_outputs, func));
            }
            PreParserOutput::Enum(en) => {
                output.push(AST::Enum(en.to_owned()));
            }
            PreParserOutput::Option(op) => {
                output.push(AST::Option(op.to_owned()));
            }
            PreParserOutput::Struct(st) => {
                output.push(AST::Struct(st.to_owned()));
            }
        }
    }

    return output;
}