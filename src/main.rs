use std::fs;

use crate::{codegen::generate_code, lexer::{TokenType, tokenize}, parser::{parse, pre_parse::pre_parse}};

mod lexer;

mod parser;

mod ty;

mod codegen;

fn main() {
    let sm_code_main = fs::read_to_string("assets/main.sqm").unwrap();

    let tokens_main = tokenize(&sm_code_main, "main.sqm").unwrap();

    let mut files = Vec::new();

    let mut pre_parser_outputs_main = pre_parse(tokens_main.clone());

    files.append(&mut pre_parser_outputs_main);

    {
        let mut i = 0;
        while i < tokens_main.len() {
            if tokens_main[i].ty == TokenType::KeyUse {
                i += 1;
                let string = if let TokenType::String(string) = tokens_main[i].ty.clone() { string } else { panic!("incorrect use use got: {:#?}", tokens_main[i]) };

                let code = fs::read_to_string(format!("assets/{}", string)).unwrap();

                let tokens = tokenize(&code, &string).unwrap();

                let mut pre_parser_outputs = pre_parse(tokens);

                files.append(&mut pre_parser_outputs);
            }

            i += 1;
        }
    }


    let ast = parse(files);

    //println!("{:#?}", ast);

    generate_code(ast);
}

/* TODO:

break & continue lables
for loops
loop loops
options
classes
better types

custom enum values
option codegen

std:
svec
avec
bvec
sbuff
hbuff
str
strv
res
op
up
sp

tags:
r_mem
w_mem
rw_mem
arg_mem
r_glob
w_glob
rw_glob
sys
unsafe
ignorible
precomp


minimum:
+avec
bvec
str
strv
res
op
up

enum
option
class
for
while
loop

multifile





 */