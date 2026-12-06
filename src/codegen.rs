use std::collections::HashSet;
use std::fs;

use crate::{
    parser::{
        AST,
        parse_func::{ASTFunc, ASTFuncSTMT},
        tree::{ASTFUNCEXPRPrefix, ASTFuncEXPR, ASTFuncEXPROperation},
    },
    ty::Type,
};

pub fn generate_code(ast: Vec<AST>) {
    let mut header = String::new();

    // 1. Najpierw wszystkie globalne bloki __cpp (np. #include)
    for node in &ast {
        if let AST::CppBlock(code) = node {
            header.push_str(code);
            header.push_str("\n\n");
        }
    }

    // 2. Forward declarations dla wszystkich structów (potrzebne tylko gdyby jakiś struct trzymał wskaźnik T* na typ zdefiniowany niżej)
    for node in &ast {
        if let AST::Struct(st) = node {
            header.push_str(&format!("struct {};\n", st.1));
        }
    }
    header.push('\n');

    // 3. Posortowane topologicznie definicje: Enum, Struct oraz Option (std::variant)
    emit_sorted_types(&ast, &mut header);

    // 4. Forward declarations wszystkich funkcji
    let mut funcs_refs = vec![];
    for node in &ast {
        if let AST::Func(func) = node {
            header.push_str(&gen_func_signature(func));
            header.push_str(";\n");
            funcs_refs.push(func.clone());
        }
    }
    header.push('\n');

    fs::write("out/includes.h", header).unwrap();

    // 5. Pełne definicje funkcji
    for node in &ast {
        if let AST::Func(func) = node {
            let mut func_code = "".to_string();
            func_code.push_str(&gen_func(func, funcs_refs.as_slice()));
            func_code.push_str("\n\n");

            let owner_name = if let Some(im) = &func.implementation {
                im.element.clone()
            } else {
                "free".to_string()
            };

            fs::write(
                format!("out/func_{}_{}.cpp", owner_name, func.name),
                func_code,
            )
            .unwrap();
        }
    }
}

/// Zbiera wszystkie nazwy typów zdefiniowanych w AST (Enum, Struct, Option)
fn collect_user_type_names(ast: &[AST]) -> HashSet<String> {
    let mut names = HashSet::new();
    for node in ast {
        match node {
            AST::Enum(en) => {
                names.insert(en.1.clone());
            }
            AST::Struct(st) => {
                names.insert(st.1.clone());
            }
            AST::Option(op) => {
                names.insert(op.1.clone());
            }
            _ => {}
        }
    }
    names
}

/// Rekurencyjnie wyciąga z obiektu `Type` wszystkie nazwy typów, które muszą mieć znany rozmiar (pełną definicję)
fn collect_type_deps(ty: &Type, user_types: &HashSet<String>, deps: &mut Vec<String>) {
    // Wskaźnik (T*) ma zawsze stały rozmiar (8 bajtów), więc nie wymaga pełnej definicji przed użyciem
    if ty.pointer_depth > 0 {
        return;
    }

    if user_types.contains(&ty.element) {
        deps.push(ty.element.clone());
    }

    // Sprawdzamy też argumenty szablonów, np. w `bvec<Token>` musimy znać pełny rozmiar `Token`
    for inner in &ty.templating {
        collect_type_deps(inner, user_types, deps);
    }
}

/// Zwraca listę nazw typów użytkownika, od których bezpośrednio zależy dany węzeł AST
fn get_node_dependencies(node: &AST, user_types: &HashSet<String>) -> Vec<String> {
    let mut deps = Vec::new();
    match node {
        AST::Enum(en) => {
            collect_type_deps(&en.2, user_types, &mut deps);
        }
        AST::Struct(st) => {
            for (field_ty, _) in &st.2 {
                collect_type_deps(field_ty, user_types, &mut deps);
            }
        }
        AST::Option(op) => {
            for (variant_ty, _) in &op.2 {
                collect_type_deps(variant_ty, user_types, &mut deps);
            }
        }
        _ => {}
    }
    deps
}

/// Emituje definicje Enum, Struct i Option w kolejności gwarantującej pełną znajomość rozmiarów dla C++
fn emit_sorted_types(ast: &[AST], header: &mut String) {
    let user_types = collect_user_type_names(ast);
    let mut emitted = HashSet::new();

    let mut pending: Vec<&AST> = ast
        .iter()
        .filter(|n| matches!(n, AST::Enum(_) | AST::Struct(_) | AST::Option(_)))
        .collect();

    while !pending.is_empty() {
        let before_len = pending.len();

        pending.retain(|node| {
            let deps = get_node_dependencies(node, &user_types);
            let self_name = match node {
                AST::Enum(en) => &en.1,
                AST::Struct(st) => &st.1,
                AST::Option(op) => &op.1,
                _ => unreachable!(),
            };

            // Gotowy do emisji, jeśli wszystkie jego zależności (poza nim samym) zostały już wyemitowane
            let ready = deps
                .iter()
                .all(|dep| dep == self_name || emitted.contains(dep));

            if ready {
                match node {
                    AST::Enum(en) => {
                        header.push_str(&gen_enum(en));
                        header.push_str("\n\n");
                    }
                    AST::Struct(st) => {
                        header.push_str(&gen_struct(st));
                        header.push_str("\n\n");
                    }
                    AST::Option(op) => {
                        header.push_str(&gen_option(op));
                        header.push_str("\n\n");
                    }
                    _ => {}
                }
                emitted.insert(self_name.clone());
                false // usuń z kolejki pending
            } else {
                true // zostaw na kolejną iterację
            }
        });

        // Zabezpieczenie przed cykliczną zależnością przez wartość (np. struct A trzyma struct B, a struct B trzyma struct A bez wskaźnika)
        if pending.len() == before_len {
            let stuck: Vec<String> = pending
                .iter()
                .map(|n| match n {
                    AST::Enum(en) => en.1.clone(),
                    AST::Struct(st) => st.1.clone(),
                    AST::Option(op) => op.1.clone(),
                    _ => String::new(),
                })
                .collect();
            panic!(
                "Cyclic value dependency detected between types (use a pointer '*' to break the cycle): {:?}",
                stuck
            );
        }
    }
}

fn gen_type(ty: &Type) -> String {
    let mut base = match ty.element.as_str() {
        "()" => {
            if ty.templating.is_empty() {
                "void".to_string()
            } else {
                let inner: Vec<String> = ty.templating.iter().map(gen_type).collect();
                format!("std::tuple<{}>", inner.join(", "))
            }
        }

        "void" => "void".to_string(),
        "bool" => "bool".to_string(),
        "str" => "std::string".to_string(),
        "strv" => "std::string_view".to_string(),

        "i8" => "int8_t".to_string(),
        "i16" => "int16_t".to_string(),
        "i32" => "int32_t".to_string(),
        "i64" => "int64_t".to_string(),

        "u8" => "uint8_t".to_string(),
        "u16" => "uint16_t".to_string(),
        "u32" => "uint32_t".to_string(),
        "u64" => "uint64_t".to_string(),

        "f32" => "std::float32_t".to_string(),
        "f64" => "std::float64_t".to_string(),

        "us" => "std::size_t".to_string(),
        "is" => "std::ptrdiff_t".to_string(),

        "avec" => {
            let inner: Vec<String> = ty.templating.iter().map(gen_type).collect();
            format!("std::vector<{}>", inner.join(", "))
        }

        "op" => {
            let inner: Vec<String> = ty.templating.iter().map(gen_type).collect();
            format!("std::optional<{}>", inner.join(", "))
        }

        "res" => {
            let inner: Vec<String> = ty.templating.iter().map(gen_type).collect();
            format!("std::expected<{}>", inner.join(", "))
        }

        other => {
            if ty.templating.is_empty() {
                other.to_string()
            } else {
                let inner: Vec<String> = ty.templating.iter().map(gen_type).collect();
                format!("{}<{}>", other, inner.join(", "))
            }
        }
    };

    if ty.pointer_depth > 0 {
        base.push_str(&"*".repeat(ty.pointer_depth));
    }

    if ty.is_ref {
        if ty.is_mut {
            format!("{}&", base)
        } else if ty.pointer_depth > 0 {
            format!("{} const&", base)
        } else {
            format!("const {}&", base)
        }
    } else {
        base
    }
}

fn gen_func_signature(func: &ASTFunc) -> String {
    if let Some(im) = &func.implementation {
        let args: Vec<String> = func
            .args
            .iter()
            .map(|(ty, name)| {
                if name == "this" {
                    format!("{} sm_this", gen_type(im))
                } else {
                    format!("{} {}", gen_type(ty), name)
                }
            })
            .collect();

        return format!(
            "{} {}_{}({})",
            gen_type(&func.ret_ty),
            gen_type(im),
            func.name,
            args.join(", ")
        );
    } else {
        let args: Vec<String> = func
            .args
            .iter()
            .map(|(ty, name)| format!("{} {}", gen_type(ty), name))
            .collect();

        return format!("{} {}({})", gen_type(&func.ret_ty), func.name, args.join(", "));
    }
}

fn gen_enum(en: &(bool, String, Type, Vec<(String, Option<i64>)>)) -> String {
    let mut out = format!("enum class {} : {} {{", en.1, gen_type(&en.2));

    for element in &en.3 {
        match element.1 {
            Some(val) => out.push_str(&format!("\n\t{} = {},", element.0, val)),
            None => out.push_str(&format!("\n\t{},", element.0)),
        }
    }

    out.push_str("\n};");
    out
}

fn gen_option(en: &(bool, String, Vec<(Type, String)>)) -> String {
    let mut out = String::new();
    let mut types = Vec::new();

    for element in &en.2 {
        let mut ty = gen_type(&element.0);
        if ty == "void" {
            ty = "std::monostate".to_string();
        }
        out.push_str(&format!("struct {}_{} final {{ {} v; }};\n", en.1, element.1, ty));
        types.push(format!("{}_{}", en.1, element.1));
    }

    out.push_str(&format!("\nusing {} = std::variant<{}>;", en.1, types.join(", ")));
    out
}

fn gen_struct(en: &(bool, String, Vec<(Type, String)>)) -> String {
    let mut out = format!("struct {} final {{", en.1);

    for element in &en.2 {
        out.push_str(&format!("\n\t{} {};", gen_type(&element.0), element.1));
    }

    out.push_str("\n};");
    out
}

fn gen_func(func: &ASTFunc, funcs: &[ASTFunc]) -> String {
    let mut out = gen_func_signature(func);
    out.push(' ');
    out.push_str(&gen_stmt(&func.body, 0, func, funcs));
    out
}

/// Zwraca pasującą metodę z `funcs` oraz informację, czy zmienna odbiorcy jest wskaźnikiem
fn resolve_method<'a>(
    target: &ASTFuncEXPR,
    callee: &str,
    current_func: &ASTFunc,
    funcs: &'a [ASTFunc],
) -> Option<(&'a ASTFunc, bool)> {
    let var_name = match target {
        ASTFuncEXPR::Indent(name) => Some(name.as_str()),
        ASTFuncEXPR::Prefix((_, inner)) => match inner.as_ref() {
            ASTFuncEXPR::Indent(name) => Some(name.as_str()),
            _ => None,
        },
        _ => None,
    }?;

    let (var_ty, _) = current_func.vars.iter().find(|(_, name)| name == var_name)?;

    let method = funcs.iter().find(|f| {
        f.name == callee
            && f.implementation
                .as_ref()
                .map_or(false, |im| im.element == var_ty.element)
    })?;

    Some((method, var_ty.pointer_depth > 0))
}

fn gen_stmt(stmt: &ASTFuncSTMT, indent: usize, current_func: &ASTFunc, funcs: &[ASTFunc]) -> String {
    let pad = "    ".repeat(indent);
    let inner_pad = "    ".repeat(indent + 1);

    match stmt {
        ASTFuncSTMT::Match((expr, arms)) => {
            let mut out = String::from("{\n");
            out.push_str(&format!(
                "{}auto&& _match_val = {};\n",
                inner_pad,
                gen_expr(expr, current_func, funcs)
            ));

            let mut is_first = true;
            for (variant_info, args, body) in arms {
                out.push_str(&inner_pad);

                match variant_info {
                    Some((ty, variant_name)) => {
                        if !is_first {
                            out.push_str("else ");
                        }
                        is_first = false;

                        let full_variant = if variant_name.is_empty() {
                            gen_type(ty)
                        } else {
                            format!("{}_{}", gen_type(ty), variant_name)
                        };

                        out.push_str(&format!(
                            "if (std::holds_alternative<{}>(_match_val)) {{\n",
                            full_variant
                        ));

                        let body_pad = "    ".repeat(indent + 2);
                        if !args.is_empty() {
                            out.push_str(&format!(
                                "{}auto& _variant_data = std::get<{}>(_match_val);\n",
                                body_pad, full_variant
                            ));
                            for (arg_ty, arg_name) in args.iter() {
                                out.push_str(&format!(
                                    "{}{} {} = _variant_data.v;\n",
                                    body_pad,
                                    gen_type(arg_ty),
                                    arg_name
                                ));
                            }
                        }

                        out.push_str(&body_pad);
                        out.push_str(&gen_stmt(body, indent + 2, current_func, funcs));
                        out.push('\n');
                        out.push_str(&inner_pad);
                        out.push_str("}\n");
                    }
                    None => {
                        if !is_first {
                            out.push_str("else ");
                        }
                        out.push_str("{\n");
                        let body_pad = "    ".repeat(indent + 2);
                        out.push_str(&body_pad);
                        out.push_str(&gen_stmt(body, indent + 2, current_func, funcs));
                        out.push('\n');
                        out.push_str(&inner_pad);
                        out.push_str("}\n");
                    }
                }
            }

            out.push_str(&pad);
            out.push('}');
            out
        }
        ASTFuncSTMT::CppBlock(code) => code.to_owned(),
        ASTFuncSTMT::Scope(stmts) => {
            let mut out = String::from("{\n");
            for s in stmts {
                out.push_str(&inner_pad);
                out.push_str(&gen_stmt(s, indent + 1, current_func, funcs));
                out.push('\n');
            }
            out.push_str(&pad);
            out.push('}');
            out
        }
        ASTFuncSTMT::Ret(expr) => match expr {
            Some(e) => format!("return {};", gen_expr(e, current_func, funcs)),
            None => "return;".to_string(),
        },
        ASTFuncSTMT::Var((ty, is_mut, name, init)) => {
            let const_prefix = if *is_mut { "" } else { "const " };
            match init {
                Some(e) => format!(
                    "{}{} {} = {};",
                    const_prefix,
                    gen_type(ty),
                    name,
                    gen_expr(e, current_func, funcs)
                ),
                None => format!("{}{} {};", const_prefix, gen_type(ty), name),
            }
        }
        ASTFuncSTMT::Set((name, expr)) => {
            format!("{} = {};", name, gen_expr(expr, current_func, funcs))
        }
        ASTFuncSTMT::While((cond, body)) => {
            format!(
                "while ({}) {}",
                gen_expr(cond, current_func, funcs),
                gen_stmt(body, indent, current_func, funcs)
            )
        }
        ASTFuncSTMT::If((cond, then_branch, else_branch)) => {
            let mut out = format!(
                "if ({}) {}",
                gen_expr(cond, current_func, funcs),
                gen_stmt(then_branch, indent, current_func, funcs)
            );
            if let Some(else_b) = else_branch {
                out.push_str(" else ");
                out.push_str(&gen_stmt(else_b, indent, current_func, funcs));
            }
            out
        }
        ASTFuncSTMT::For((init, cond, step)) => {
            format!(
                "for ({} {} {}) {{}}",
                gen_stmt(init, 0, current_func, funcs),
                gen_stmt(cond, 0, current_func, funcs),
                gen_stmt(step, 0, current_func, funcs)
            )
        }
        ASTFuncSTMT::Break() => "break;".to_string(),
        ASTFuncSTMT::Continue() => "continue;".to_string(),
        ASTFuncSTMT::Expr(expr) => match &**expr {
            other => format!("{};", gen_expr(other, current_func, funcs)),
        },
    }
}

fn gen_expr(expr: &ASTFuncEXPR, current_func: &ASTFunc, funcs: &[ASTFunc]) -> String {
    match expr {
        ASTFuncEXPR::Int(n) => n.to_string(),
        ASTFuncEXPR::Float(f) => f.to_string(),
        ASTFuncEXPR::Bool(b) => b.to_string(),
        ASTFuncEXPR::Stringc(s) => format!("\"{}\"", s),
        ASTFuncEXPR::Indent(name) => {
            if name == "this" {
                "sm_this".to_string()
            } else {
                name.clone()
            }
        }

        ASTFuncEXPR::OptionInit((ty, variant, args)) => {
            let args_str: Vec<String> = args
                .iter()
                .map(|a| gen_expr(a, current_func, funcs))
                .collect();
            format!("{}_{}{{{}}}", gen_type(ty), variant, args_str.join(", "))
        }

        ASTFuncEXPR::Typec(_t) => todo!("type arguments not implemented yet"),

        ASTFuncEXPR::FuncCall((callee, target, args)) => {
            if callee == "is" {
                if let (Some(t), [ASTFuncEXPR::TypeDicolon((ty, member))]) =
                    (target, args.as_slice())
                {
                    return format!(
                        "std::holds_alternative<{}_{}>({})",
                        gen_type(ty),
                        member,
                        gen_expr(t, current_func, funcs)
                    );
                }
            }

            if callee == "println" && target.is_none() {
                let args_str: Vec<String> = args
                    .iter()
                    .map(|a| gen_expr(a, current_func, funcs))
                    .collect();
                return format!("(std::cout << {} << '\\n')", args_str.join(" << "));
            }

            if let Some(t) = target {
                if callee == "clone" && args.is_empty() {
                    return gen_expr(t, current_func, funcs);
                }
                if callee == "push" {
                    let args_str: Vec<String> = args
                        .iter()
                        .map(|a| gen_expr(a, current_func, funcs))
                        .collect();
                    return format!(
                        "{}.push_back({})",
                        gen_expr(t, current_func, funcs),
                        args_str.join(", ")
                    );
                }

                if callee == "to_str" && args.is_empty() {
                    return format!("std::to_string({})", gen_expr(t, current_func, funcs));
                }

                if let Some((method, is_pointer)) =
                    resolve_method(t, callee, current_func, funcs)
                {
                    let im = method.implementation.as_ref().unwrap();
                    let mut all_args = Vec::with_capacity(args.len() + 1);

                    let this_expr = if is_pointer && im.pointer_depth == 0 {
                        format!("(*{})", gen_expr(t, current_func, funcs))
                    } else {
                        gen_expr(t, current_func, funcs)
                    };

                    all_args.push(this_expr);
                    all_args.extend(
                        args.iter()
                            .map(|a| gen_expr(a, current_func, funcs)),
                    );

                    return format!("{}_{}({})", gen_type(im), callee, all_args.join(", "));
                }
            }

            let args_str: Vec<String> = args
                .iter()
                .map(|a| gen_expr(a, current_func, funcs))
                .collect();
            match target {
                Some(t) => format!(
                    "{}.{}({})",
                    gen_expr(t, current_func, funcs),
                    callee,
                    args_str.join(", ")
                ),
                None => format!("{}({})", callee, args_str.join(", ")),
            }
        }
        ASTFuncEXPR::TypeDicolon((ty, member)) => {
            if ty.element == "avec" && member == "new" {
                return format!("{}()", gen_type(ty));
            }
            format!("{}::{}", gen_type(ty), member)
        }

        ASTFuncEXPR::Prefix((op, expr)) => match op {
            ASTFUNCEXPRPrefix::Negative => format!("(-{})", gen_expr(expr, current_func, funcs)),
            ASTFUNCEXPRPrefix::Not => format!("(!{})", gen_expr(expr, current_func, funcs)),
            ASTFUNCEXPRPrefix::Ref | ASTFUNCEXPRPrefix::RefMut => {
                gen_expr(expr, current_func, funcs)
            }
            ASTFUNCEXPRPrefix::Deref => format!("(*{})", gen_expr(expr, current_func, funcs)),
        },

        ASTFuncEXPR::DotMember((field, target)) => {
            format!("{}.{}", gen_expr(target, current_func, funcs), field)
        }

        ASTFuncEXPR::Operation((op, left, right)) => {
            let op_str = match op {
                ASTFuncEXPROperation::Add | ASTFuncEXPROperation::StrAdd => "+",
                ASTFuncEXPROperation::Sub => "-",
                ASTFuncEXPROperation::Mul => "*",
                ASTFuncEXPROperation::Div => "/",
                ASTFuncEXPROperation::Mod => "%",
                ASTFuncEXPROperation::LAnd => "&&",
                ASTFuncEXPROperation::LOr => "||",
                ASTFuncEXPROperation::LXor => "!=",
                ASTFuncEXPROperation::BAnd => "&",
                ASTFuncEXPROperation::BOr => "|",
                ASTFuncEXPROperation::BXor => "^",
                ASTFuncEXPROperation::Eq => "==",
                ASTFuncEXPROperation::Neq => "!=",
                ASTFuncEXPROperation::Lt => "<",
                ASTFuncEXPROperation::Lte => "<=",
                ASTFuncEXPROperation::Gt => ">",
                ASTFuncEXPROperation::Gte => ">=",
            };

            if matches!(op, ASTFuncEXPROperation::LXor) {
                format!(
                    "((bool)({}) != (bool)({}))",
                    gen_expr(left, current_func, funcs),
                    gen_expr(right, current_func, funcs)
                )
            } else {
                format!(
                    "({} {} {})",
                    gen_expr(left, current_func, funcs),
                    op_str,
                    gen_expr(right, current_func, funcs)
                )
            }
        }

        ASTFuncEXPR::Index((target, index)) => {
            format!(
                "{}.get({})",
                gen_expr(target, current_func, funcs),
                gen_expr(index, current_func, funcs)
            )
        }

        ASTFuncEXPR::Range((inclusive, start, end)) => {
            if *inclusive {
                format!(
                    "std::views::iota({}, ({}) + 1)",
                    gen_expr(start, current_func, funcs),
                    gen_expr(end, current_func, funcs)
                )
            } else {
                format!(
                    "std::views::iota({}, {})",
                    gen_expr(start, current_func, funcs),
                    gen_expr(end, current_func, funcs)
                )
            }
        }
    }
}