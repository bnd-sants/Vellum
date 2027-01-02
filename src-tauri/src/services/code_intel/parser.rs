use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};
use tree_sitter::{Language, Node, Parser, Tree};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AstLanguage {
    TypeScript,
    Tsx,
    JavaScript,
    Rust,
    Python,
    Go,
    Css,
    Json,
}

impl AstLanguage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TypeScript => "typescript",
            Self::Tsx => "tsx",
            Self::JavaScript => "javascript",
            Self::Rust => "rust",
            Self::Python => "python",
            Self::Go => "go",
            Self::Css => "css",
            Self::Json => "json",
        }
    }

    pub fn ts_language(self) -> Language {
        match self {
            Self::TypeScript => Language::from(tree_sitter_typescript::LANGUAGE_TYPESCRIPT),
            Self::Tsx => Language::from(tree_sitter_typescript::LANGUAGE_TSX),
            Self::JavaScript => Language::from(tree_sitter_javascript::LANGUAGE),
            Self::Rust => Language::from(tree_sitter_rust::LANGUAGE),
            Self::Python => Language::from(tree_sitter_python::LANGUAGE),
            Self::Go => Language::from(tree_sitter_go::LANGUAGE),
            Self::Css => Language::from(tree_sitter_css::LANGUAGE),
            Self::Json => Language::from(tree_sitter_json::LANGUAGE),
        }
    }
}

pub fn detect_ast_language(path: &Path) -> Option<AstLanguage> {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("ts" | "mts" | "cts") => Some(AstLanguage::TypeScript),
        Some("tsx") => Some(AstLanguage::Tsx),
        Some("js" | "jsx" | "mjs" | "cjs") => Some(AstLanguage::JavaScript),
        Some("rs") => Some(AstLanguage::Rust),
        Some("py") => Some(AstLanguage::Python),
        Some("go") => Some(AstLanguage::Go),
        Some("css" | "scss") => Some(AstLanguage::Css),
        Some("json") => Some(AstLanguage::Json),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtractedSymbol {
    pub kind: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub qualified_name: String,
    pub start_line: usize,
    pub end_line: usize,
    pub signature: String,
    pub is_exported: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FileTokens {
    pub imports: Vec<String>,
    pub references: Vec<String>,
}

pub fn parse_source(lang: AstLanguage, source: &str) -> AppResult<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&lang.ts_language())
        .map_err(|e| AppError::Other(format!("Falha ao configurar gramática {}: {e}", lang.as_str())))?;
    parser
        .parse(source, None)
        .ok_or_else(|| AppError::Other("Falha ao gerar árvore AST.".to_string()))
}

fn node_text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or("")
}

fn first_line_signature(node: Node<'_>, source: &str) -> String {
    let text = node_text(node, source);
    let first = text.lines().next().unwrap_or("").trim();
    if first.chars().count() > 110 {
        let short: String = first.chars().take(107).collect();
        format!("{short}...")
    } else {
        first.to_string()
    }
}

fn make_symbol(
    kind: &str,
    name: String,
    parent: Option<String>,
    node: Node<'_>,
    source: &str,
    is_exported: bool,
) -> ExtractedSymbol {
    let qualified_name = match &parent {
        Some(p) => format!("{p}.{name}"),
        None => name.clone(),
    };
    ExtractedSymbol {
        kind: kind.to_string(),
        name,
        parent,
        qualified_name,
        start_line: node.start_position().row + 1,
        end_line: node.end_position().row + 1,
        signature: first_line_signature(node, source),
        is_exported,
    }
}

fn is_pascal_case(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_uppercase() && chars.any(|c| c.is_ascii_lowercase())
}

fn contains_jsx_node(node: Node<'_>) -> bool {
    let k = node.kind();
    if k == "jsx_element" || k == "jsx_self_closing_element" || k == "jsx_fragment" {
        return true;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if contains_jsx_node(child) {
            return true;
        }
    }
    false
}

/// Extracts accurate AST symbols (with `start_line`, `end_line`, `parent`, and `is_exported`)
/// using native `tree-sitter` parsers.
pub fn extract_ast_symbols(lang: AstLanguage, source: &str) -> AppResult<Vec<ExtractedSymbol>> {
    let tree = parse_source(lang, source)?;
    let root = tree.root_node();
    let mut out = Vec::new();

    match lang {
        AstLanguage::TypeScript | AstLanguage::Tsx | AstLanguage::JavaScript => {
            walk_ts_top(root, source, &mut out, false);
        }
        AstLanguage::Rust => walk_rust(root, source, &mut out, None),
        AstLanguage::Python => walk_python(root, source, &mut out, None),
        AstLanguage::Go => walk_go(root, source, &mut out),
        AstLanguage::Css => walk_css(root, source, &mut out),
        AstLanguage::Json => walk_json(root, source, &mut out),
    }

    Ok(out)
}

// ---------------------------------------------------------------------------
// TypeScript / TSX / JavaScript AST extractor
// ---------------------------------------------------------------------------

fn walk_ts_top(node: Node<'_>, source: &str, out: &mut Vec<ExtractedSymbol>, inherited_export: bool) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        match child.kind() {
            "import_statement" | "comment" => continue,
            "export_statement" => {
                walk_ts_top(child, source, out, true);
            }
            "class_declaration" | "abstract_class_declaration" => {
                if let Some(name_node) = child.child_by_field_name("name") {
                    let cls_name = node_text(name_node, source).to_string();
                    out.push(make_symbol(
                        "class",
                        cls_name.clone(),
                        None,
                        child,
                        source,
                        inherited_export,
                    ));
                    if let Some(body) = child.child_by_field_name("body") {
                        walk_ts_class_body(body, source, &cls_name, out);
                    }
                }
            }
            "interface_declaration" => {
                if let Some(name_node) = child.child_by_field_name("name") {
                    out.push(make_symbol(
                        "interface",
                        node_text(name_node, source).to_string(),
                        None,
                        child,
                        source,
                        inherited_export,
                    ));
                }
            }
            "type_alias_declaration" => {
                if let Some(name_node) = child.child_by_field_name("name") {
                    out.push(make_symbol(
                        "type",
                        node_text(name_node, source).to_string(),
                        None,
                        child,
                        source,
                        inherited_export,
                    ));
                }
            }
            "enum_declaration" => {
                if let Some(name_node) = child.child_by_field_name("name") {
                    out.push(make_symbol(
                        "enum",
                        node_text(name_node, source).to_string(),
                        None,
                        child,
                        source,
                        inherited_export,
                    ));
                }
            }
            "function_declaration" | "generator_function_declaration" => {
                if let Some(name_node) = child.child_by_field_name("name") {
                    let fn_name = node_text(name_node, source).to_string();
                    let kind = if is_pascal_case(&fn_name) && contains_jsx_node(child) {
                        "component"
                    } else {
                        "function"
                    };
                    out.push(make_symbol(
                        kind,
                        fn_name.clone(),
                        None,
                        child,
                        source,
                        inherited_export,
                    ));
                    if kind == "component" {
                        if let Some(body) = child.child_by_field_name("body") {
                            walk_ts_component_handlers(body, source, &fn_name, out);
                        }
                    }
                }
            }
            "lexical_declaration" | "variable_declaration" => {
                extract_ts_var_decl(child, source, None, inherited_export, out);
            }
            _ => {}
        }
    }
}

fn walk_ts_class_body(
    body: Node<'_>,
    source: &str,
    class_name: &str,
    out: &mut Vec<ExtractedSymbol>,
) {
    let mut cursor = body.walk();
    for member in body.children(&mut cursor) {
        match member.kind() {
            "method_definition" | "abstract_method_signature" => {
                if let Some(name_node) = member.child_by_field_name("name") {
                    let m_name = node_text(name_node, source).to_string();
                    out.push(make_symbol(
                        "method",
                        m_name,
                        Some(class_name.to_string()),
                        member,
                        source,
                        true,
                    ));
                }
            }
            "public_field_definition" | "field_definition" => {
                if let (Some(name_node), Some(val_node)) = (
                    member.child_by_field_name("name"),
                    member.child_by_field_name("value"),
                ) {
                    if matches!(val_node.kind(), "arrow_function" | "function_expression") {
                        let m_name = node_text(name_node, source).to_string();
                        out.push(make_symbol(
                            "method",
                            m_name,
                            Some(class_name.to_string()),
                            member,
                            source,
                            true,
                        ));
                    }
                }
            }
            _ => {}
        }
    }
}

fn extract_ts_var_decl(
    decl_node: Node<'_>,
    source: &str,
    parent: Option<&str>,
    is_exported: bool,
    out: &mut Vec<ExtractedSymbol>,
) {
    let mut cursor = decl_node.walk();
    for child in decl_node.children(&mut cursor) {
        if child.kind() != "variable_declarator" {
            continue;
        }
        let Some(name_node) = child.child_by_field_name("name") else {
            continue;
        };
        if name_node.kind() != "identifier" {
            continue;
        }
        let var_name = node_text(name_node, source).to_string();
        let value = child.child_by_field_name("value");
        let type_ann = child
            .child_by_field_name("type")
            .map(|n| node_text(n, source))
            .unwrap_or("");

        let is_react_type = type_ann.contains("React.FC")
            || type_ann.contains("FunctionComponent")
            || type_ann.contains("FC<")
            || type_ann.trim() == ": FC";

        let (kind, fn_body_node) = match value {
            Some(v) if matches!(v.kind(), "arrow_function" | "function_expression") => {
                let kind = if is_react_type || (is_pascal_case(&var_name) && contains_jsx_node(v)) {
                    "component"
                } else {
                    "fn"
                };
                (kind, v.child_by_field_name("body"))
            }
            Some(v) if v.kind() == "call_expression" => {
                let callee = v
                    .child_by_field_name("function")
                    .map(|f| node_text(f, source))
                    .unwrap_or("");
                if callee.ends_with("useCallback") {
                    ("fn", None)
                } else if callee.ends_with("forwardRef") || callee.ends_with("memo") {
                    ("component", None)
                } else if is_exported {
                    ("const", None)
                } else {
                    continue;
                }
            }
            _ => {
                if is_exported {
                    ("const", None)
                } else {
                    continue;
                }
            }
        };

        out.push(make_symbol(
            kind,
            var_name.clone(),
            parent.map(ToString::to_string),
            decl_node,
            source,
            is_exported,
        ));

        if kind == "component" {
            if let Some(body) = fn_body_node {
                walk_ts_component_handlers(body, source, &var_name, out);
            }
        }
    }
}

fn walk_ts_component_handlers(
    body: Node<'_>,
    source: &str,
    component_name: &str,
    out: &mut Vec<ExtractedSymbol>,
) {
    let mut cursor = body.walk();
    for stmt in body.children(&mut cursor) {
        match stmt.kind() {
            "lexical_declaration" | "variable_declaration" => {
                extract_ts_var_decl(stmt, source, Some(component_name), false, out);
            }
            "function_declaration" => {
                if let Some(name_node) = stmt.child_by_field_name("name") {
                    out.push(make_symbol(
                        "fn",
                        node_text(name_node, source).to_string(),
                        Some(component_name.to_string()),
                        stmt,
                        source,
                        false,
                    ));
                }
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Rust AST extractor
// ---------------------------------------------------------------------------

fn rust_is_pub(node: Node<'_>) -> bool {
    let mut cursor = node.walk();
    let is_pub = node
        .children(&mut cursor)
        .any(|c| c.kind() == "visibility_modifier");
    is_pub
}

fn walk_rust(node: Node<'_>, source: &str, out: &mut Vec<ExtractedSymbol>, parent: Option<&str>) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        let is_pub = rust_is_pub(child);
        match child.kind() {
            "function_item" => {
                if let Some(name_node) = child.child_by_field_name("name") {
                    let kind = if parent.is_some() { "method" } else { "fn" };
                    out.push(make_symbol(
                        kind,
                        node_text(name_node, source).to_string(),
                        parent.map(ToString::to_string),
                        child,
                        source,
                        is_pub,
                    ));
                }
            }
            "struct_item" => {
                if let Some(name_node) = child.child_by_field_name("name") {
                    out.push(make_symbol(
                        "struct",
                        node_text(name_node, source).to_string(),
                        parent.map(ToString::to_string),
                        child,
                        source,
                        is_pub,
                    ));
                }
            }
            "enum_item" => {
                if let Some(name_node) = child.child_by_field_name("name") {
                    out.push(make_symbol(
                        "enum",
                        node_text(name_node, source).to_string(),
                        parent.map(ToString::to_string),
                        child,
                        source,
                        is_pub,
                    ));
                }
            }
            "trait_item" => {
                if let Some(name_node) = child.child_by_field_name("name") {
                    let t_name = node_text(name_node, source).to_string();
                    out.push(make_symbol(
                        "trait",
                        t_name.clone(),
                        parent.map(ToString::to_string),
                        child,
                        source,
                        is_pub,
                    ));
                    if let Some(body) = child.child_by_field_name("body") {
                        walk_rust_trait_body(body, source, &t_name, out);
                    }
                }
            }
            "impl_item" => {
                let target_type = child
                    .child_by_field_name("type")
                    .map(|n| node_text(n, source).trim().to_string())
                    .unwrap_or_else(|| "impl".to_string());
                let short_target = target_type
                    .split('<')
                    .next()
                    .unwrap_or(&target_type)
                    .trim()
                    .to_string();
                out.push(make_symbol(
                    "impl",
                    short_target.clone(),
                    parent.map(ToString::to_string),
                    child,
                    source,
                    false,
                ));
                if let Some(body) = child.child_by_field_name("body") {
                    walk_rust(body, source, out, Some(&short_target));
                }
            }
            "mod_item" => {
                if let Some(name_node) = child.child_by_field_name("name") {
                    let m_name = node_text(name_node, source).to_string();
                    out.push(make_symbol(
                        "mod",
                        m_name.clone(),
                        parent.map(ToString::to_string),
                        child,
                        source,
                        is_pub,
                    ));
                    if let Some(body) = child.child_by_field_name("body") {
                        walk_rust(body, source, out, Some(&m_name));
                    }
                }
            }
            "const_item" => {
                if parent.is_none() {
                    if let Some(name_node) = child.child_by_field_name("name") {
                        out.push(make_symbol(
                            "const",
                            node_text(name_node, source).to_string(),
                            None,
                            child,
                            source,
                            is_pub,
                        ));
                    }
                }
            }
            "type_item" => {
                if let Some(name_node) = child.child_by_field_name("name") {
                    out.push(make_symbol(
                        "type",
                        node_text(name_node, source).to_string(),
                        parent.map(ToString::to_string),
                        child,
                        source,
                        is_pub,
                    ));
                }
            }
            _ => {}
        }
    }
}

fn walk_rust_trait_body(
    body: Node<'_>,
    source: &str,
    trait_name: &str,
    out: &mut Vec<ExtractedSymbol>,
) {
    let mut cursor = body.walk();
    for item in body.children(&mut cursor) {
        if matches!(item.kind(), "function_signature_item" | "function_item") {
            if let Some(name_node) = item.child_by_field_name("name") {
                out.push(make_symbol(
                    "method",
                    node_text(name_node, source).to_string(),
                    Some(trait_name.to_string()),
                    item,
                    source,
                    true,
                ));
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Python AST extractor
// ---------------------------------------------------------------------------

fn walk_python(node: Node<'_>, source: &str, out: &mut Vec<ExtractedSymbol>, parent: Option<&str>) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        let target = if child.kind() == "decorated_definition" {
            child.child_by_field_name("definition").unwrap_or(child)
        } else {
            child
        };
        match target.kind() {
            "class_definition" => {
                if let Some(name_node) = target.child_by_field_name("name") {
                    let cls_name = node_text(name_node, source).to_string();
                    out.push(make_symbol(
                        "class",
                        cls_name.clone(),
                        parent.map(ToString::to_string),
                        child,
                        source,
                        !cls_name.starts_with('_'),
                    ));
                    if let Some(body) = target.child_by_field_name("body") {
                        walk_python(body, source, out, Some(&cls_name));
                    }
                }
            }
            "function_definition" => {
                if let Some(name_node) = target.child_by_field_name("name") {
                    let fn_name = node_text(name_node, source).to_string();
                    let kind = if parent.is_some() { "method" } else { "fn" };
                    out.push(make_symbol(
                        kind,
                        fn_name.clone(),
                        parent.map(ToString::to_string),
                        child,
                        source,
                        !fn_name.starts_with('_'),
                    ));
                }
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Go AST extractor
// ---------------------------------------------------------------------------

fn go_is_exported(name: &str) -> bool {
    name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
}

fn walk_go(node: Node<'_>, source: &str, out: &mut Vec<ExtractedSymbol>) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        match child.kind() {
            "function_declaration" => {
                if let Some(name_node) = child.child_by_field_name("name") {
                    let name = node_text(name_node, source).to_string();
                    let exp = go_is_exported(&name);
                    out.push(make_symbol("fn", name, None, child, source, exp));
                }
            }
            "method_declaration" => {
                if let Some(name_node) = child.child_by_field_name("name") {
                    let name = node_text(name_node, source).to_string();
                    let exp = go_is_exported(&name);
                    let receiver = child
                        .child_by_field_name("receiver")
                        .map(|r| {
                            node_text(r, source)
                                .trim_matches(|c: char| "()* ".contains(c))
                                .split_whitespace()
                                .last()
                                .unwrap_or("")
                                .trim_start_matches('*')
                                .to_string()
                        })
                        .filter(|s| !s.is_empty());
                    out.push(make_symbol("method", name, receiver, child, source, exp));
                }
            }
            "type_declaration" => {
                let mut tc = child.walk();
                for spec in child.children(&mut tc) {
                    if spec.kind() == "type_spec" {
                        if let Some(name_node) = spec.child_by_field_name("name") {
                            let name = node_text(name_node, source).to_string();
                            let exp = go_is_exported(&name);
                            let kind = match spec.child_by_field_name("type").map(|t| t.kind()) {
                                Some("struct_type") => "struct",
                                Some("interface_type") => "interface",
                                _ => "type",
                            };
                            out.push(make_symbol(kind, name, None, spec, source, exp));
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// CSS & JSON AST extractors
// ---------------------------------------------------------------------------

fn walk_css(node: Node<'_>, source: &str, out: &mut Vec<ExtractedSymbol>) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        match child.kind() {
            "rule_set" => {
                if let Some(sel) = child.child(0) {
                    let name = node_text(sel, source).trim().to_string();
                    if !name.is_empty() {
                        out.push(make_symbol("rule", name, None, child, source, true));
                    }
                }
            }
            "keyframes_statement" => {
                let sig = first_line_signature(child, source);
                out.push(make_symbol("keyframes", sig, None, child, source, true));
            }
            _ => {}
        }
    }
}

fn walk_json(node: Node<'_>, source: &str, out: &mut Vec<ExtractedSymbol>) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "object" {
            let mut oc = child.walk();
            for member in child.children(&mut oc) {
                if member.kind() == "pair" {
                    if let Some(key) = member.child_by_field_name("key") {
                        let name = node_text(key, source).trim_matches('"').to_string();
                        out.push(make_symbol("key", name, None, member, source, true));
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Referenced identifier & import extraction (for incremental index & PageRank)
// ---------------------------------------------------------------------------

/// Extracts imported symbols and referenced identifiers from the AST (ignoring comments & strings).
pub fn extract_file_tokens(lang: AstLanguage, source: &str) -> AppResult<FileTokens> {
    let tree = parse_source(lang, source)?;
    let mut imports = HashSet::new();
    let mut references = HashSet::new();

    fn visit(
        node: Node<'_>,
        source: &str,
        in_import: bool,
        imports: &mut HashSet<String>,
        references: &mut HashSet<String>,
    ) {
        let kind = node.kind();
        if matches!(
            kind,
            "comment" | "line_comment" | "block_comment" | "string" | "string_literal" | "raw_string_literal" | "template_string"
        ) {
            return;
        }

        let now_in_import = in_import
            || matches!(
                kind,
                "import_statement"
                    | "import_declaration"
                    | "import_from_statement"
                    | "use_declaration"
            );

        if matches!(
            kind,
            "identifier" | "type_identifier" | "property_identifier" | "field_identifier"
        ) {
            let text = node_text(node, source);
            if text.len() >= 3 && !is_noise_identifier(text) {
                if now_in_import {
                    imports.insert(text.to_string());
                } else {
                    references.insert(text.to_string());
                }
            }
        }

        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            visit(child, source, now_in_import, imports, references);
        }
    }

    visit(tree.root_node(), source, false, &mut imports, &mut references);

    let mut imports_vec: Vec<String> = imports.into_iter().collect();
    let mut refs_vec: Vec<String> = references.into_iter().collect();
    imports_vec.sort();
    refs_vec.sort();

    Ok(FileTokens {
        imports: imports_vec,
        references: refs_vec,
    })
}

fn is_noise_identifier(ident: &str) -> bool {
    matches!(
        ident,
        "self"
            | "Self"
            | "this"
            | "true"
            | "false"
            | "null"
            | "None"
            | "Some"
            | "Ok"
            | "Err"
            | "String"
            | "Vec"
            | "Option"
            | "Result"
            | "bool"
            | "usize"
            | "u64"
            | "i32"
            | "str"
            | "string"
            | "number"
            | "boolean"
            | "void"
            | "any"
            | "unknown"
            | "Promise"
            | "Record"
            | "Array"
            | "React"
            | "useState"
            | "useEffect"
            | "useMemo"
            | "useCallback"
            | "useRef"
            | "className"
            | "return"
            | "from"
            | "import"
            | "export"
            | "const"
            | "let"
            | "var"
            | "async"
            | "await"
            | "std"
            | "crate"
            | "super"
            | "pub"
            | "len"
            | "push"
            | "clone"
            | "map"
            | "filter"
            | "iter"
            | "into"
            | "unwrap"
            | "default"
            | "new"
            | "fmt"
            | "err"
            | "res"
            | "val"
            | "key"
            | "idx"
            | "item"
            | "data"
            | "props"
            | "state"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_typescript_classes_methods_components_and_skips_imports() {
        let src = r#"
import {
  type Cents,
  type LocalDate,
} from './types';

export type PlanId = string;
export const PAYMENT_METHOD_LABELS: Record<string, string> = { pix: 'PIX' };
export const appRouter = createBrowserRouter([]);
export const isToothFDI = (n: number) => n > 10;

export const PlanCard: React.FC<{ id: string }> = ({ id }) => {
  const handleApprove = async () => { return id; };
  return <div>{id}</div>;
};

export class InMemoryTreatmentPlansRepository {
  constructor(private seed: number) {}
  async approvePlan(id: PlanId): Promise<void> {
    if (id) {
      return;
    }
  }
  private updateDraftPlan(id: PlanId) {}
}
"#;
        let syms = extract_ast_symbols(AstLanguage::Tsx, src).unwrap();
        let pairs: Vec<(&str, &str)> = syms
            .iter()
            .map(|s| (s.kind.as_str(), s.qualified_name.as_str()))
            .collect();

        assert!(!pairs.iter().any(|(_, q)| q.contains("Cents") || q.contains("LocalDate")));
        assert!(pairs.contains(&("type", "PlanId")));
        assert!(pairs.contains(&("const", "PAYMENT_METHOD_LABELS")));
        assert!(pairs.contains(&("const", "appRouter")));
        assert!(pairs.contains(&("fn", "isToothFDI")));
        assert!(pairs.contains(&("component", "PlanCard")));
        assert!(pairs.contains(&("fn", "PlanCard.handleApprove")));
        assert!(pairs.contains(&("class", "InMemoryTreatmentPlansRepository")));
        assert!(pairs.contains(&("method", "InMemoryTreatmentPlansRepository.approvePlan")));
        assert!(pairs.contains(&("method", "InMemoryTreatmentPlansRepository.updateDraftPlan")));
        assert!(!pairs.iter().any(|(_, q)| *q == "if"));

        let approve = syms
            .iter()
            .find(|s| s.name == "approvePlan")
            .expect("approvePlan found");
        assert!(approve.end_line > approve.start_line);
    }

    #[test]
    fn parses_rust_python_and_go_symbols() {
        let rs = r#"
pub struct Engine {}
impl Engine {
    pub fn run(&self) {}
}
"#;
        let rs_syms = extract_ast_symbols(AstLanguage::Rust, rs).unwrap();
        assert!(rs_syms.iter().any(|s| s.kind == "struct" && s.name == "Engine"));
        assert!(rs_syms
            .iter()
            .any(|s| s.kind == "method" && s.qualified_name == "Engine.run"));

        let py = r#"
class Service:
    async def fetch(self):
        return 1

def helper():
    pass
"#;
        let py_syms = extract_ast_symbols(AstLanguage::Python, py).unwrap();
        assert!(py_syms.iter().any(|s| s.kind == "class" && s.name == "Service"));
        assert!(py_syms
            .iter()
            .any(|s| s.kind == "method" && s.qualified_name == "Service.fetch"));
        assert!(py_syms.iter().any(|s| s.kind == "fn" && s.name == "helper"));

        let go = r#"
package main
type Store struct {}
func (s *Store) Save() {}
func main() {}
"#;
        let go_syms = extract_ast_symbols(AstLanguage::Go, go).unwrap();
        assert!(go_syms.iter().any(|s| s.kind == "struct" && s.name == "Store"));
        assert!(go_syms
            .iter()
            .any(|s| s.kind == "method" && s.qualified_name == "Store.Save"));
        assert!(go_syms.iter().any(|s| s.kind == "fn" && s.name == "main"));
    }
}
