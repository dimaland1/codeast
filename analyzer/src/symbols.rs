use anyhow::{Context, Result};
use serde::Serialize;
use std::fs;
use std::path::Path;
use tree_sitter::{Language, Parser, Query, QueryCursor};

use crate::complexity::ComplexityMetrics;

// ============================================================================
// Symbol Types
// ============================================================================

#[derive(Debug, Clone, Serialize, Default)]
pub struct FileSymbols {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub functions: Vec<FunctionSymbol>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<TypeSymbol>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<ClassSymbol>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<VariableSymbol>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub structs: Vec<StructSymbol>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub enums: Vec<EnumSymbol>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub traits: Vec<TraitSymbol>,
}

impl FileSymbols {
    pub fn is_empty(&self) -> bool {
        self.functions.is_empty()
            && self.types.is_empty()
            && self.classes.is_empty()
            && self.variables.is_empty()
            && self.structs.is_empty()
            && self.enums.is_empty()
            && self.traits.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Parameter {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub param_type: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FunctionSymbol {
    pub name: String,
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exported: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub calls: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<Parameter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub return_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_async: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub decorators: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doc_comment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub complexity: Option<ComplexityMetrics>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TypeSymbol {
    pub name: String,
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exported: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MethodSymbol {
    pub name: String,
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_static: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_async: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<Parameter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub return_type: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClassSymbol {
    pub name: String,
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exported: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub methods: Vec<MethodSymbol>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub decorators: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VariableSymbol {
    pub name: String,
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exported: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StructSymbol {
    pub name: String,
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EnumSymbol {
    pub name: String,
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exported: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TraitSymbol {
    pub name: String,
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public: Option<bool>,
}

// ============================================================================
// JS/TS Symbol Extraction
// ============================================================================

const JS_SYMBOLS_QUERY: &str = r#"
; Exported function declarations
(export_statement
  declaration: (function_declaration
    name: (identifier) @exported_function))

; Export default function declarations
(export_statement
  "default"
  declaration: (function_declaration
    name: (identifier) @default_function))

; Export default arrow/function expressions
(export_statement
  "default"
  (identifier) @default_variable)

; Non-exported function declarations
(function_declaration
  name: (identifier) @function) @func_node

; Exported arrow functions and regular functions via variable
(export_statement
  declaration: (lexical_declaration
    (variable_declarator
      name: (identifier) @exported_variable)))

; Non-exported const/let/var at top level
(lexical_declaration
  (variable_declarator
    name: (identifier) @variable)) @var_node

; Exported interface declarations (TypeScript)
(export_statement
  declaration: (interface_declaration
    name: (type_identifier) @exported_interface))

; Non-exported interface declarations
(interface_declaration
  name: (type_identifier) @interface) @interface_node

; Exported type alias declarations (TypeScript)
(export_statement
  declaration: (type_alias_declaration
    name: (type_identifier) @exported_type))

; Non-exported type alias declarations
(type_alias_declaration
  name: (type_identifier) @type_alias) @type_node

; Exported enum declarations (TypeScript)
(export_statement
  declaration: (enum_declaration
    name: (identifier) @exported_enum))

; Non-exported enum declarations
(enum_declaration
  name: (identifier) @enum) @enum_node
"#;

const JS_CLASS_QUERY: &str = r#"
; Exported class declarations
(export_statement
  declaration: (class_declaration
    name: (_) @exported_class))

; Export default class declarations
(export_statement
  "default"
  declaration: (class_declaration
    name: (_) @default_class))

; Non-exported class declarations
(class_declaration
  name: (_) @class) @class_node

; Class with body for method extraction
(class_declaration
  name: (_) @class_with_methods
  body: (class_body) @class_body_node)
"#;

fn get_js_language_for_extension(ext: &str) -> Option<Language> {
    match ext {
        // Use TypeScript grammar for plain JS files as it correctly detects exports
        // and is backward compatible with JavaScript syntax
        "js" | "jsx" => Some(tree_sitter_typescript::language_typescript()),
        "ts" => Some(tree_sitter_typescript::language_typescript()),
        "tsx" => Some(tree_sitter_typescript::language_tsx()),
        _ => None,
    }
}

pub fn extract_js_symbols(file_path: &Path) -> Result<FileSymbols> {
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    let language = get_js_language_for_extension(ext)
        .with_context(|| format!("Unsupported JS extension: {}", ext))?;

    let source_code = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read file: {}", file_path.display()))?;

    extract_js_symbols_from_source(&source_code, language)
}

pub fn extract_js_symbols_from_source(source_code: &str, language: Language) -> Result<FileSymbols> {
    let mut parser = Parser::new();
    parser
        .set_language(language)
        .context("Failed to set parser language")?;

    let tree = parser
        .parse(source_code, None)
        .context("Failed to parse source code")?;

    let source_bytes = source_code.as_bytes();
    let mut symbols = FileSymbols::default();
    let mut exported_nodes: std::collections::HashSet<usize> = std::collections::HashSet::new();

    // Process main symbols query
    if let Ok(query) = Query::new(language, JS_SYMBOLS_QUERY) {
        let mut cursor = QueryCursor::new();

        // First pass: collect all exported names
        for match_ in cursor.matches(&query, tree.root_node(), source_bytes) {
            for capture in match_.captures {
                let capture_name = &query.capture_names()[capture.index as usize];
                if capture_name.starts_with("exported_") {
                    exported_nodes.insert(capture.node.start_position().row);
                }
            }
        }

        // Reset cursor for second pass
        let mut cursor = QueryCursor::new();
        process_js_query(&query, &mut cursor, &tree, source_bytes, &mut symbols, &exported_nodes)?;
    }

    // Process class query separately (uses JavaScript grammar which differs from TypeScript)
    if let Ok(class_query) = Query::new(language, JS_CLASS_QUERY) {
        let mut cursor = QueryCursor::new();
        process_js_class_query(&class_query, &mut cursor, &tree, source_bytes, &mut symbols, &exported_nodes)?;
    }

    // Sort by line number
    symbols.functions.sort_by_key(|s| s.line);
    symbols.types.sort_by_key(|s| s.line);
    symbols.classes.sort_by_key(|s| s.line);
    symbols.variables.sort_by_key(|s| s.line);
    symbols.enums.sort_by_key(|s| s.line);

    Ok(symbols)
}

/// Check if a variable_declarator contains an arrow function or function expression
fn is_arrow_or_function_expression(node: tree_sitter::Node) -> bool {
    // node is the identifier, we need to check its sibling (the value) in the variable_declarator
    if let Some(parent) = node.parent() {
        if parent.kind() == "variable_declarator" {
            for i in 0..parent.child_count() {
                if let Some(child) = parent.child(i) {
                    // Check for arrow functions and function expressions
                    // Different grammars may use slightly different node kinds
                    if matches!(child.kind(), "arrow_function" | "function_expression" | "function") {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Find the arrow function or function expression node from a variable identifier
fn find_arrow_function_node(node: tree_sitter::Node) -> Option<tree_sitter::Node> {
    if let Some(parent) = node.parent() {
        if parent.kind() == "variable_declarator" {
            for i in 0..parent.child_count() {
                if let Some(child) = parent.child(i) {
                    if matches!(child.kind(), "arrow_function" | "function_expression" | "function") {
                        return Some(child);
                    }
                }
            }
        }
    }
    None
}

/// Extract parameters from a function node
fn extract_js_parameters(node: tree_sitter::Node, source_bytes: &[u8]) -> Vec<Parameter> {
    let mut parameters = Vec::new();

    // Look for formal_parameters or parameters node
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if matches!(child.kind(), "formal_parameters" | "parameters") {
                // Iterate through parameter children
                for j in 0..child.child_count() {
                    if let Some(param_node) = child.child(j) {
                        match param_node.kind() {
                            "required_parameter" | "optional_parameter" => {
                                // Extract parameter name and type
                                let mut name = None;
                                let mut param_type = None;

                                for k in 0..param_node.child_count() {
                                    if let Some(sub_node) = param_node.child(k) {
                                        match sub_node.kind() {
                                            "identifier" if name.is_none() => {
                                                name = sub_node.utf8_text(source_bytes).ok().map(|s| s.to_string());
                                            }
                                            "type_annotation" => {
                                                param_type = sub_node.utf8_text(source_bytes).ok().map(|s| s.trim_start_matches(':').trim().to_string());
                                            }
                                            _ => {}
                                        }
                                    }
                                }

                                if let Some(n) = name {
                                    parameters.push(Parameter { name: n, param_type });
                                }
                            }
                            "identifier" => {
                                // Simple parameter without type annotation
                                if let Ok(name) = param_node.utf8_text(source_bytes) {
                                    parameters.push(Parameter {
                                        name: name.to_string(),
                                        param_type: None,
                                    });
                                }
                            }
                            _ => {}
                        }
                    }
                }
                break;
            }
        }
    }

    parameters
}

/// Extract return type from a function node (TypeScript)
fn extract_js_return_type(node: tree_sitter::Node, source_bytes: &[u8]) -> Option<String> {
    // Look for type_annotation after the parameters
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if child.kind() == "type_annotation" {
                // Check if this is after the parameters (not a parameter type)
                if let Some(prev) = node.child(i.saturating_sub(1)) {
                    if matches!(prev.kind(), "formal_parameters" | "parameters") {
                        return child.utf8_text(source_bytes)
                            .ok()
                            .map(|s| s.trim_start_matches(':').trim().to_string());
                    }
                }
            }
        }
    }
    None
}

/// Check if a function is async
fn is_js_async_function(node: tree_sitter::Node, source_bytes: &[u8]) -> bool {
    // Check if the function or its parent has an "async" keyword
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if child.kind() == "async" || child.utf8_text(source_bytes).ok() == Some("async") {
                return true;
            }
        }
    }

    // Check parent for async keyword (for arrow functions assigned to variables)
    if let Some(parent) = node.parent() {
        for i in 0..parent.child_count() {
            if let Some(child) = parent.child(i) {
                if child.kind() == "async" || child.utf8_text(source_bytes).ok() == Some("async") {
                    return true;
                }
            }
        }
    }

    false
}

/// Extract JSDoc comment preceding a node
fn extract_jsdoc_comment(node: tree_sitter::Node, source_bytes: &[u8]) -> Option<String> {
    // Look for comment nodes before this node
    if let Some(parent) = node.parent() {
        let node_index = (0..parent.child_count())
            .find(|&i| parent.child(i).map_or(false, |c| c.id() == node.id()))?;

        // Check previous siblings for comments
        for i in (0..node_index).rev() {
            if let Some(prev) = parent.child(i) {
                if prev.kind() == "comment" {
                    if let Ok(text) = prev.utf8_text(source_bytes) {
                        // Only extract JSDoc style comments (/** ... */)
                        if text.starts_with("/**") && text.ends_with("*/") {
                            return Some(text.to_string());
                        }
                    }
                }
                // Stop at non-comment nodes (but skip whitespace)
                if prev.kind() != "comment" && !prev.utf8_text(source_bytes).map_or(false, |t| t.trim().is_empty()) {
                    break;
                }
            }
        }
    }
    None
}

/// Extract TypeScript decorators from a function/class node
fn extract_ts_decorators(node: tree_sitter::Node, source_bytes: &[u8]) -> Vec<String> {
    let mut decorators = Vec::new();

    // Check if parent is a decorated_definition
    if let Some(parent) = node.parent() {
        if parent.kind() == "decorated_definition" || parent.kind() == "class_declaration" {
            // Look for decorator children in parent or grandparent
            let check_node = if parent.kind() == "decorated_definition" {
                parent
            } else if let Some(gp) = parent.parent() {
                if gp.kind() == "decorated_definition" {
                    gp
                } else {
                    parent
                }
            } else {
                parent
            };

            for i in 0..check_node.child_count() {
                if let Some(child) = check_node.child(i) {
                    if child.kind() == "decorator" {
                        if let Ok(text) = child.utf8_text(source_bytes) {
                            decorators.push(text.to_string());
                        }
                    }
                }
            }
        }
    }

    decorators
}

/// Extract methods from a class body node
fn extract_class_methods(class_node: tree_sitter::Node, source_bytes: &[u8]) -> Vec<MethodSymbol> {
    let mut methods = Vec::new();

    // Find the class_body child
    for i in 0..class_node.child_count() {
        if let Some(body) = class_node.child(i) {
            if body.kind() == "class_body" {
                // Iterate through class body children
                for j in 0..body.child_count() {
                    if let Some(member) = body.child(j) {
                        if member.kind() == "method_definition" {
                            // Extract method details
                            let mut name = None;
                            let mut is_static = false;
                            let mut is_async = false;
                            let mut parameters = Vec::new();

                            for k in 0..member.child_count() {
                                if let Some(child) = member.child(k) {
                                    match child.kind() {
                                        "property_identifier" | "identifier" => {
                                            if name.is_none() {
                                                name = child.utf8_text(source_bytes).ok().map(|s| s.to_string());
                                            }
                                        }
                                        "static" => {
                                            is_static = true;
                                        }
                                        "async" => {
                                            is_async = true;
                                        }
                                        "formal_parameters" => {
                                            parameters = extract_js_parameters(member, source_bytes);
                                        }
                                        _ => {}
                                    }
                                }
                            }

                            // Extract return type if present
                            let return_type = extract_js_return_type(member, source_bytes);

                            if let Some(method_name) = name {
                                let line = member.start_position().row + 1;
                                methods.push(MethodSymbol {
                                    name: method_name,
                                    line,
                                    is_static: if is_static { Some(true) } else { None },
                                    is_async: if is_async { Some(true) } else { None },
                                    parameters,
                                    return_type,
                                });
                            }
                        }
                    }
                }
                break;
            }
        }
    }

    methods
}

fn process_js_query(
    query: &Query,
    cursor: &mut QueryCursor,
    tree: &tree_sitter::Tree,
    source_bytes: &[u8],
    symbols: &mut FileSymbols,
    exported_nodes: &std::collections::HashSet<usize>,
) -> Result<()> {
    use anyhow::Context;

    for match_ in cursor.matches(&query, tree.root_node(), source_bytes) {
        for capture in match_.captures {
            let capture_name = &query.capture_names()[capture.index as usize];
            let node = capture.node;
            let name = node
                .utf8_text(source_bytes)
                .context("Failed to extract node text")?
                .to_string();
            let line = node.start_position().row + 1;

            match capture_name.as_str() {
                "exported_function" => {
                    // Find the parent function_declaration node to extract detailed info
                    let func_node = node.parent().unwrap_or(node);
                    let parameters = extract_js_parameters(func_node, source_bytes);
                    let return_type = extract_js_return_type(func_node, source_bytes);
                    let is_async = is_js_async_function(func_node, source_bytes);
                    let decorators = extract_ts_decorators(func_node, source_bytes);
                    let doc_comment = extract_jsdoc_comment(func_node, source_bytes);

                    symbols.functions.push(FunctionSymbol {
                        name,
                        line,
                        exported: Some(true),
                        public: None,
                        calls: Vec::new(),
                        parameters,
                        return_type,
                        is_async: if is_async { Some(true) } else { None },
                        decorators,
                        doc_comment,
                        complexity: None,
                    });
                }
                "function" => {
                    // Check if this is inside an export statement
                    if !exported_nodes.contains(&(line - 1)) {
                        let func_node = node.parent().unwrap_or(node);
                        let parameters = extract_js_parameters(func_node, source_bytes);
                        let return_type = extract_js_return_type(func_node, source_bytes);
                        let is_async = is_js_async_function(func_node, source_bytes);
                        let decorators = extract_ts_decorators(func_node, source_bytes);
                        let doc_comment = extract_jsdoc_comment(func_node, source_bytes);

                        symbols.functions.push(FunctionSymbol {
                            name,
                            line,
                            exported: Some(false),
                            public: None,
                            calls: Vec::new(),
                            parameters,
                            return_type,
                            is_async: if is_async { Some(true) } else { None },
                            decorators,
                            doc_comment,
                            complexity: None,
                        });
                    }
                }
                "exported_variable" => {
                    if is_arrow_or_function_expression(node) {
                        // For arrow functions, find the arrow_function node
                        let func_node = find_arrow_function_node(node).unwrap_or(node);
                        let parameters = extract_js_parameters(func_node, source_bytes);
                        let return_type = extract_js_return_type(func_node, source_bytes);
                        let is_async = is_js_async_function(func_node, source_bytes);
                        let decorators = extract_ts_decorators(func_node, source_bytes);
                        let doc_comment = extract_jsdoc_comment(node.parent().unwrap_or(node), source_bytes);

                        symbols.functions.push(FunctionSymbol {
                            name,
                            line,
                            exported: Some(true),
                            public: None,
                            calls: Vec::new(),
                            parameters,
                            return_type,
                            is_async: if is_async { Some(true) } else { None },
                            decorators,
                            doc_comment,
                            complexity: None,
                        });
                    } else {
                        symbols.variables.push(VariableSymbol {
                            name,
                            line,
                            exported: Some(true),
                        });
                    }
                }
                "variable" => {
                    // Only include top-level variables, skip if already exported
                    // Check if this is at program level by going up the parent chain
                    // identifier -> variable_declarator -> lexical_declaration -> program
                    let is_top_level = node
                        .parent()
                        .and_then(|p| p.parent())
                        .and_then(|p| p.parent())
                        .map(|p| p.kind() == "program")
                        .unwrap_or(false);

                    if is_top_level && !exported_nodes.contains(&(line - 1)) {
                        if is_arrow_or_function_expression(node) {
                            let func_node = find_arrow_function_node(node).unwrap_or(node);
                            let parameters = extract_js_parameters(func_node, source_bytes);
                            let return_type = extract_js_return_type(func_node, source_bytes);
                            let is_async = is_js_async_function(func_node, source_bytes);
                            let decorators = extract_ts_decorators(func_node, source_bytes);
                            let doc_comment = extract_jsdoc_comment(node.parent().unwrap_or(node), source_bytes);

                            symbols.functions.push(FunctionSymbol {
                                name,
                                line,
                                exported: Some(false),
                                public: None,
                                calls: Vec::new(),
                                parameters,
                                return_type,
                                is_async: if is_async { Some(true) } else { None },
                                decorators,
                                doc_comment,
                                complexity: None,
                            });
                        } else {
                            symbols.variables.push(VariableSymbol {
                                name,
                                line,
                                exported: Some(false),
                            });
                        }
                    }
                }
                "default_function" => {
                    let func_node = node.parent().unwrap_or(node);
                    let parameters = extract_js_parameters(func_node, source_bytes);
                    let return_type = extract_js_return_type(func_node, source_bytes);
                    let is_async = is_js_async_function(func_node, source_bytes);
                    let decorators = extract_ts_decorators(func_node, source_bytes);
                    let doc_comment = extract_jsdoc_comment(func_node, source_bytes);

                    symbols.functions.push(FunctionSymbol {
                        name,
                        line,
                        exported: Some(true), // export default is exported
                        public: None,
                        calls: Vec::new(),
                        parameters,
                        return_type,
                        is_async: if is_async { Some(true) } else { None },
                        decorators,
                        doc_comment,
                        complexity: None,
                    });
                }
                "default_variable" => {
                    // This could be a function or a regular variable
                    // For now, treat as a variable (could be improved)
                    symbols.variables.push(VariableSymbol {
                        name,
                        line,
                        exported: Some(true),
                    });
                }
                "exported_interface" | "exported_type" => {
                    symbols.types.push(TypeSymbol {
                        name,
                        line,
                        exported: Some(true),
                    });
                }
                "interface" | "type_alias" => {
                    if !exported_nodes.contains(&(line - 1)) {
                        symbols.types.push(TypeSymbol {
                            name,
                            line,
                            exported: Some(false),
                        });
                    }
                }
                "exported_enum" => {
                    symbols.enums.push(EnumSymbol {
                        name,
                        line,
                        exported: Some(true),
                        public: None,
                    });
                }
                "enum" => {
                    if !exported_nodes.contains(&(line - 1)) {
                        symbols.enums.push(EnumSymbol {
                            name,
                            line,
                            exported: Some(false),
                            public: None,
                        });
                    }
                }
                _ => {}
            }
        }
    }

    Ok(())
}

fn process_js_class_query(
    query: &Query,
    cursor: &mut QueryCursor,
    tree: &tree_sitter::Tree,
    source_bytes: &[u8],
    symbols: &mut FileSymbols,
    _exported_nodes: &std::collections::HashSet<usize>,
) -> Result<()> {
    use anyhow::Context;

    let mut exported_lines: std::collections::HashSet<usize> = std::collections::HashSet::new();
    let mut class_nodes: std::collections::HashMap<usize, tree_sitter::Node> = std::collections::HashMap::new();

    // First pass: collect exported class lines
    for match_ in cursor.matches(&query, tree.root_node(), source_bytes) {
        for capture in match_.captures {
            let capture_name = &query.capture_names()[capture.index as usize];
            if capture_name.as_str() == "exported_class" || capture_name.as_str() == "default_class" {
                let node = capture.node;
                let name = node
                    .utf8_text(source_bytes)
                    .context("Failed to extract node text")?
                    .to_string();
                let line = node.start_position().row + 1;

                // Find the parent class_declaration node
                let class_node = node.parent().unwrap_or(node);
                let methods = extract_class_methods(class_node, source_bytes);
                let decorators = extract_ts_decorators(class_node, source_bytes);

                exported_lines.insert(line);
                class_nodes.insert(line, class_node);
                symbols.classes.push(ClassSymbol {
                    name,
                    line,
                    exported: Some(true),
                    methods,
                    decorators,
                });
            }
        }
    }

    // Reset cursor for second pass
    let mut cursor2 = QueryCursor::new();

    // Second pass: add non-exported classes
    for match_ in cursor2.matches(&query, tree.root_node(), source_bytes) {
        for capture in match_.captures {
            let capture_name = &query.capture_names()[capture.index as usize];
            if capture_name.as_str() == "class" {
                let node = capture.node;
                let name = node
                    .utf8_text(source_bytes)
                    .context("Failed to extract node text")?
                    .to_string();
                let line = node.start_position().row + 1;

                // Only add if not already added as exported
                if !exported_lines.contains(&line) {
                    let class_node = node.parent().unwrap_or(node);
                    let methods = extract_class_methods(class_node, source_bytes);
                    let decorators = extract_ts_decorators(class_node, source_bytes);

                    symbols.classes.push(ClassSymbol {
                        name,
                        line,
                        exported: Some(false),
                        methods,
                        decorators,
                    });
                }
            }
        }
    }

    Ok(())
}

// ============================================================================
// Rust Symbol Extraction
// ============================================================================

const RUST_SYMBOLS_QUERY: &str = r#"
; Public function declarations
(function_item
  (visibility_modifier) @pub_fn_vis
  name: (identifier) @pub_function)

; Private function declarations (no visibility modifier)
(function_item
  name: (identifier) @function) @fn_node

; Public struct declarations
(struct_item
  (visibility_modifier) @pub_struct_vis
  name: (type_identifier) @pub_struct)

; Private struct declarations
(struct_item
  name: (type_identifier) @struct) @struct_node

; Public enum declarations
(enum_item
  (visibility_modifier) @pub_enum_vis
  name: (type_identifier) @pub_enum)

; Private enum declarations
(enum_item
  name: (type_identifier) @enum) @enum_node

; Public trait declarations
(trait_item
  (visibility_modifier) @pub_trait_vis
  name: (type_identifier) @pub_trait)

; Private trait declarations
(trait_item
  name: (type_identifier) @trait) @trait_node

; Impl blocks - methods for types
(impl_item
  type: (type_identifier) @impl_type
  body: (declaration_list
    (function_item
      name: (identifier) @impl_method))) @impl_block

; Impl blocks with visibility modifier on method
(impl_item
  type: (type_identifier) @impl_type_pub
  body: (declaration_list
    (function_item
      (visibility_modifier) @method_vis
      name: (identifier) @impl_pub_method)))

; Type aliases
(type_item
  (visibility_modifier)? @type_vis
  name: (type_identifier) @type_alias)

; Constants
(const_item
  (visibility_modifier)? @const_vis
  name: (identifier) @constant)

; Static items
(static_item
  (visibility_modifier)? @static_vis
  name: (identifier) @static_var)
"#;

pub fn extract_rust_symbols(file_path: &Path) -> Result<FileSymbols> {
    let source_code = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read file: {}", file_path.display()))?;

    extract_rust_symbols_from_source(&source_code)
}

pub fn extract_rust_symbols_from_source(source_code: &str) -> Result<FileSymbols> {
    let language = tree_sitter_rust::language();

    let mut parser = Parser::new();
    parser
        .set_language(language)
        .context("Failed to set Rust parser language")?;

    let tree = parser
        .parse(source_code, None)
        .context("Failed to parse Rust source code")?;

    let query = Query::new(language, RUST_SYMBOLS_QUERY)
        .context("Failed to compile Rust symbols query")?;

    let mut cursor = QueryCursor::new();
    let source_bytes = source_code.as_bytes();

    let mut symbols = FileSymbols::default();
    let mut public_lines: std::collections::HashSet<usize> = std::collections::HashSet::new();
    let mut seen_functions: std::collections::HashSet<(String, usize)> = std::collections::HashSet::new();

    // First pass: collect lines with visibility modifiers
    for match_ in cursor.matches(&query, tree.root_node(), source_bytes) {
        for capture in match_.captures {
            let capture_name = &query.capture_names()[capture.index as usize];
            if capture_name.ends_with("_vis") {
                // The visibility modifier - mark this line as public
                let line = capture.node.start_position().row;
                public_lines.insert(line);
            }
        }
    }

    // Reset cursor for second pass
    let mut cursor = QueryCursor::new();

    // Track current impl type for methods
    let mut current_impl_type: Option<String> = None;

    for match_ in cursor.matches(&query, tree.root_node(), source_bytes) {
        // First check for impl_type to set context
        for capture in match_.captures.iter() {
            let capture_name = &query.capture_names()[capture.index as usize];
            if capture_name.as_str() == "impl_type" || capture_name.as_str() == "impl_type_pub" {
                if let Ok(impl_name) = capture.node.utf8_text(source_bytes) {
                    current_impl_type = Some(impl_name.to_string());
                }
            }
        }

        for capture in match_.captures {
            let capture_name = &query.capture_names()[capture.index as usize];
            let node = capture.node;
            let name = node
                .utf8_text(source_bytes)
                .context("Failed to extract node text")?
                .to_string();
            let line = node.start_position().row + 1;

            match capture_name.as_str() {
                "pub_function" => {
                    let key = (name.clone(), line);
                    if !seen_functions.contains(&key) {
                        seen_functions.insert(key);
                        symbols.functions.push(FunctionSymbol {
                            name,
                            line,
                            exported: None,
                            public: Some(true),
                            calls: Vec::new(),
                            parameters: Vec::new(),
                            return_type: None,
                            is_async: None,
                            decorators: Vec::new(),
                            doc_comment: None,
                            complexity: None,
                        });
                    }
                }
                "function" => {
                    let key = (name.clone(), line);
                    // Check if this function has a visibility modifier
                    if !public_lines.contains(&(line - 1)) && !seen_functions.contains(&key) {
                        seen_functions.insert(key);
                        symbols.functions.push(FunctionSymbol {
                            name,
                            line,
                            exported: None,
                            public: Some(false),
                            calls: Vec::new(),
                            parameters: Vec::new(),
                            return_type: None,
                            is_async: None,
                            decorators: Vec::new(),
                            doc_comment: None,
                            complexity: None,
                        });
                    }
                }
                "impl_method" => {
                    // Method in impl block (private by default)
                    let key = (name.clone(), line);
                    if !seen_functions.contains(&key) {
                        seen_functions.insert(key);
                        let method_name = if let Some(ref impl_type) = current_impl_type {
                            format!("{}::{}", impl_type, name)
                        } else {
                            name
                        };
                        symbols.functions.push(FunctionSymbol {
                            name: method_name,
                            line,
                            exported: None,
                            public: Some(false),
                            calls: Vec::new(),
                            parameters: Vec::new(),
                            return_type: None,
                            is_async: None,
                            decorators: Vec::new(),
                            doc_comment: None,
                            complexity: None,
                        });
                    }
                }
                "impl_pub_method" => {
                    // Public method in impl block
                    let key = (name.clone(), line);
                    if !seen_functions.contains(&key) {
                        seen_functions.insert(key);
                        let method_name = if let Some(ref impl_type) = current_impl_type {
                            format!("{}::{}", impl_type, name)
                        } else {
                            name
                        };
                        symbols.functions.push(FunctionSymbol {
                            name: method_name,
                            line,
                            exported: None,
                            public: Some(true),
                            calls: Vec::new(),
                            parameters: Vec::new(),
                            return_type: None,
                            is_async: None,
                            decorators: Vec::new(),
                            doc_comment: None,
                            complexity: None,
                        });
                    }
                }
                "pub_struct" => {
                    symbols.structs.push(StructSymbol {
                        name,
                        line,
                        public: Some(true),
                    });
                }
                "struct" => {
                    if !public_lines.contains(&(line - 1)) {
                        symbols.structs.push(StructSymbol {
                            name,
                            line,
                            public: Some(false),
                        });
                    }
                }
                "pub_enum" => {
                    symbols.enums.push(EnumSymbol {
                        name,
                        line,
                        exported: None,
                        public: Some(true),
                    });
                }
                "enum" => {
                    if !public_lines.contains(&(line - 1)) {
                        symbols.enums.push(EnumSymbol {
                            name,
                            line,
                            exported: None,
                            public: Some(false),
                        });
                    }
                }
                "pub_trait" => {
                    symbols.traits.push(TraitSymbol {
                        name,
                        line,
                        public: Some(true),
                    });
                }
                "trait" => {
                    if !public_lines.contains(&(line - 1)) {
                        symbols.traits.push(TraitSymbol {
                            name,
                            line,
                            public: Some(false),
                        });
                    }
                }
                "type_alias" => {
                    // Type aliases go to types
                    let is_public = public_lines.contains(&(line - 1));
                    symbols.types.push(TypeSymbol {
                        name,
                        line,
                        exported: Some(is_public),
                    });
                }
                "constant" => {
                    // Constants go to variables
                    let is_public = public_lines.contains(&(line - 1));
                    symbols.variables.push(VariableSymbol {
                        name,
                        line,
                        exported: Some(is_public),
                    });
                }
                "static_var" => {
                    // Statics go to variables
                    let is_public = public_lines.contains(&(line - 1));
                    symbols.variables.push(VariableSymbol {
                        name,
                        line,
                        exported: Some(is_public),
                    });
                }
                _ => {}
            }
        }
    }

    // Sort by line number
    symbols.functions.sort_by_key(|s| s.line);
    symbols.structs.sort_by_key(|s| s.line);
    symbols.enums.sort_by_key(|s| s.line);
    symbols.traits.sort_by_key(|s| s.line);
    symbols.types.sort_by_key(|s| s.line);
    symbols.variables.sort_by_key(|s| s.line);

    Ok(symbols)
}

// ============================================================================
// Python Symbol Extraction
// ============================================================================

const PYTHON_SYMBOLS_QUERY: &str = r#"
; Function definitions
(function_definition
  name: (identifier) @function
  parameters: (parameters) @params
  body: (block) @body) @func_node

; Async function definitions
(function_definition
  "async" @async_marker
  name: (identifier) @async_function)

; Class definitions
(class_definition
  name: (identifier) @class
  body: (block) @class_body) @class_node

; Decorated function definitions
(decorated_definition
  (decorator)+ @decorator
  definition: (function_definition
    name: (identifier) @decorated_function))

; Decorated class definitions
(decorated_definition
  (decorator)+ @decorator
  definition: (class_definition
    name: (identifier) @decorated_class))
"#;

/// Extract parameters from a Python function node
fn extract_python_parameters(node: tree_sitter::Node, source_bytes: &[u8]) -> Vec<Parameter> {
    let mut parameters = Vec::new();

    // Find the parameters node
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if child.kind() == "parameters" {
                // Iterate through parameter children
                for j in 0..child.child_count() {
                    if let Some(param_node) = child.child(j) {
                        match param_node.kind() {
                            "identifier" => {
                                // Simple parameter
                                if let Ok(name) = param_node.utf8_text(source_bytes) {
                                    // Skip 'self' and 'cls' as they're implicit
                                    if name != "self" && name != "cls" {
                                        parameters.push(Parameter {
                                            name: name.to_string(),
                                            param_type: None,
                                        });
                                    }
                                }
                            }
                            "typed_parameter" | "default_parameter" => {
                                // Parameter with type annotation or default value
                                let mut name = None;
                                let mut param_type = None;

                                for k in 0..param_node.child_count() {
                                    if let Some(sub_node) = param_node.child(k) {
                                        match sub_node.kind() {
                                            "identifier" if name.is_none() => {
                                                name = sub_node.utf8_text(source_bytes).ok().map(|s| s.to_string());
                                            }
                                            "type" => {
                                                param_type = sub_node.utf8_text(source_bytes).ok().map(|s| s.to_string());
                                            }
                                            _ => {}
                                        }
                                    }
                                }

                                if let Some(n) = name {
                                    if n != "self" && n != "cls" {
                                        parameters.push(Parameter { name: n, param_type });
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                break;
            }
        }
    }

    parameters
}

/// Extract decorators from a decorated_definition node
fn extract_python_decorators(node: tree_sitter::Node, source_bytes: &[u8]) -> Vec<String> {
    let mut decorators = Vec::new();

    // Check if this node is inside a decorated_definition
    if let Some(parent) = node.parent() {
        if parent.kind() == "decorated_definition" {
            for i in 0..parent.child_count() {
                if let Some(child) = parent.child(i) {
                    if child.kind() == "decorator" {
                        if let Ok(text) = child.utf8_text(source_bytes) {
                            decorators.push(text.to_string());
                        }
                    }
                }
            }
        }
    }

    decorators
}

/// Check if a Python function is async
fn is_python_async_function(node: tree_sitter::Node, source_bytes: &[u8]) -> bool {
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if child.kind() == "async" || child.utf8_text(source_bytes).ok() == Some("async") {
                return true;
            }
        }
    }
    false
}

/// Extract methods from a Python class body
fn extract_python_class_methods(class_node: tree_sitter::Node, source_bytes: &[u8]) -> Vec<MethodSymbol> {
    let mut methods = Vec::new();

    // Find the class body
    for i in 0..class_node.child_count() {
        if let Some(body) = class_node.child(i) {
            if body.kind() == "block" {
                // Iterate through class body children
                for j in 0..body.child_count() {
                    if let Some(member) = body.child(j) {
                        let mut func_node = None;
                        let mut is_decorated = false;

                        // Check if it's a decorated function or plain function
                        if member.kind() == "decorated_definition" {
                            is_decorated = true;
                            // Find the function_definition inside
                            for k in 0..member.child_count() {
                                if let Some(child) = member.child(k) {
                                    if child.kind() == "function_definition" {
                                        func_node = Some(child);
                                        break;
                                    }
                                }
                            }
                        } else if member.kind() == "function_definition" {
                            func_node = Some(member);
                        }

                        if let Some(func) = func_node {
                            // Extract method details
                            let mut name = None;
                            let is_async = is_python_async_function(func, source_bytes);
                            let mut parameters = Vec::new();

                            for k in 0..func.child_count() {
                                if let Some(child) = func.child(k) {
                                    match child.kind() {
                                        "identifier" => {
                                            if name.is_none() {
                                                name = child.utf8_text(source_bytes).ok().map(|s| s.to_string());
                                            }
                                        }
                                        "parameters" => {
                                            parameters = extract_python_parameters(func, source_bytes);
                                        }
                                        _ => {}
                                    }
                                }
                            }

                            if let Some(method_name) = name {
                                let line = func.start_position().row + 1;

                                // Determine if static method by checking decorators
                                let is_static = if is_decorated {
                                    let decorators = extract_python_decorators(func, source_bytes);
                                    decorators.iter().any(|d| d.contains("staticmethod"))
                                } else {
                                    false
                                };

                                methods.push(MethodSymbol {
                                    name: method_name,
                                    line,
                                    is_static: if is_static { Some(true) } else { None },
                                    is_async: if is_async { Some(true) } else { None },
                                    parameters,
                                    return_type: None, // Python doesn't always have return type annotations
                                });
                            }
                        }
                    }
                }
                break;
            }
        }
    }

    methods
}

pub fn extract_python_symbols(file_path: &Path) -> Result<FileSymbols> {
    let source_code = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read file: {}", file_path.display()))?;

    extract_python_symbols_from_source(&source_code)
}

pub fn extract_python_symbols_from_source(source_code: &str) -> Result<FileSymbols> {
    let language = tree_sitter_python::language();

    let mut parser = Parser::new();
    parser
        .set_language(language)
        .context("Failed to set Python parser language")?;

    let tree = parser
        .parse(source_code, None)
        .context("Failed to parse Python source code")?;

    let query = Query::new(language, PYTHON_SYMBOLS_QUERY)
        .context("Failed to compile Python symbols query")?;

    let mut cursor = QueryCursor::new();
    let source_bytes = source_code.as_bytes();

    let mut symbols = FileSymbols::default();
    let mut seen_functions: std::collections::HashSet<(String, usize)> = std::collections::HashSet::new();
    let mut seen_classes: std::collections::HashSet<(String, usize)> = std::collections::HashSet::new();

    for match_ in cursor.matches(&query, tree.root_node(), source_bytes) {
        for capture in match_.captures {
            let capture_name = &query.capture_names()[capture.index as usize];
            let node = capture.node;
            let name = node
                .utf8_text(source_bytes)
                .context("Failed to extract node text")?
                .to_string();
            let line = node.start_position().row + 1;

            match capture_name.as_str() {
                "function" | "async_function" | "decorated_function" => {
                    let key = (name.clone(), line);
                    if !seen_functions.contains(&key) {
                        seen_functions.insert(key);

                        // Find the function_definition node
                        let func_node = node.parent().unwrap_or(node);

                        // In Python, functions starting with _ are private by convention
                        let is_public = !name.starts_with('_') || name.starts_with("__") && name.ends_with("__");
                        let parameters = extract_python_parameters(func_node, source_bytes);
                        let is_async = is_python_async_function(func_node, source_bytes);
                        let decorators = extract_python_decorators(func_node, source_bytes);

                        symbols.functions.push(FunctionSymbol {
                            name,
                            line,
                            exported: Some(is_public),
                            public: Some(is_public),
                            calls: Vec::new(),
                            parameters,
                            return_type: None,
                            is_async: if is_async { Some(true) } else { None },
                            decorators,
                            doc_comment: None,
                            complexity: None,
                        });
                    }
                }
                "class" | "decorated_class" => {
                    let key = (name.clone(), line);
                    if !seen_classes.contains(&key) {
                        seen_classes.insert(key);

                        // Find the class_definition node
                        let class_node = node.parent().unwrap_or(node);

                        let is_public = !name.starts_with('_');
                        let methods = extract_python_class_methods(class_node, source_bytes);
                        let decorators = extract_python_decorators(class_node, source_bytes);

                        symbols.classes.push(ClassSymbol {
                            name,
                            line,
                            exported: Some(is_public),
                            methods,
                            decorators,
                        });
                    }
                }
                _ => {}
            }
        }
    }

    // Sort by line number
    symbols.functions.sort_by_key(|s| s.line);
    symbols.classes.sort_by_key(|s| s.line);

    Ok(symbols)
}

/// Extract Python symbols with function calls
pub fn extract_python_symbols_with_calls(file_path: &Path) -> Result<FileSymbols> {
    let source_code = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read file: {}", file_path.display()))?;

    extract_python_symbols_with_calls_from_source(&source_code)
}

pub fn extract_python_symbols_with_calls_from_source(source_code: &str) -> Result<FileSymbols> {
    let mut symbols = extract_python_symbols_from_source(source_code)?;

    let language = tree_sitter_python::language();
    let mut parser = Parser::new();
    parser.set_language(language).context("Failed to set Python parser language")?;

    let tree = parser.parse(source_code, None).context("Failed to parse Python source code")?;
    let source_bytes = source_code.as_bytes();

    // Extract calls for each function
    for func in &mut symbols.functions {
        let calls = extract_python_calls_for_function(&tree, source_bytes, func.line);
        func.calls = calls;
    }

    // Extract top-level calls (not inside any function)
    let top_level_calls = extract_python_top_level_calls(&tree, source_bytes);
    if !top_level_calls.is_empty() {
        symbols.functions.push(FunctionSymbol {
            name: "<module>".to_string(),
            line: 1,
            exported: Some(false),
            public: None,
            calls: top_level_calls,
            parameters: Vec::new(),
            return_type: None,
            is_async: None,
            decorators: Vec::new(),
            doc_comment: None,
            complexity: None,
        });
    }

    Ok(symbols)
}

/// Extract function calls at the top level in Python (not inside any function)
fn extract_python_top_level_calls(tree: &tree_sitter::Tree, source_bytes: &[u8]) -> Vec<String> {
    let mut calls = Vec::new();
    let mut seen = std::collections::HashSet::new();

    collect_python_top_level_calls(tree.root_node(), source_bytes, &mut calls, &mut seen);

    calls.sort();
    calls.dedup();
    calls
}

/// Collect calls at top level only in Python
fn collect_python_top_level_calls(
    node: tree_sitter::Node,
    source_bytes: &[u8],
    calls: &mut Vec<String>,
    seen: &mut std::collections::HashSet<String>,
) {
    let kind = node.kind();

    // Skip if we're inside a function or class - those calls are handled separately
    if matches!(kind, "function_definition" | "class_definition") {
        return;
    }

    // Collect call
    if kind == "call" {
        if let Some(func_child) = node.child(0) {
            let call_name = match func_child.kind() {
                "identifier" => {
                    func_child.utf8_text(source_bytes).ok().map(|s| s.to_string())
                }
                "attribute" => {
                    extract_python_attribute_call_name(func_child, source_bytes)
                }
                _ => None,
            };

            if let Some(name) = call_name {
                if !seen.contains(&name) {
                    seen.insert(name.clone());
                    calls.push(name);
                }
            }
        }
    }

    // Recurse into children (but not into functions/classes)
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            collect_python_top_level_calls(child, source_bytes, calls, seen);
        }
    }
}

fn extract_python_calls_for_function(tree: &tree_sitter::Tree, source_bytes: &[u8], func_line: usize) -> Vec<String> {
    let mut calls = Vec::new();
    let mut seen = std::collections::HashSet::new();

    if let Some(func_node) = find_python_function_at_line(tree.root_node(), func_line) {
        collect_python_calls(func_node, source_bytes, &mut calls, &mut seen);
    }

    calls.sort();
    calls.dedup();
    calls
}

fn find_python_function_at_line(node: tree_sitter::Node, target_line: usize) -> Option<tree_sitter::Node> {
    let kind = node.kind();
    let line = node.start_position().row + 1;

    if kind == "function_definition" && line == target_line {
        return Some(node);
    }

    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if let Some(found) = find_python_function_at_line(child, target_line) {
                return Some(found);
            }
        }
    }

    None
}

fn collect_python_calls(node: tree_sitter::Node, source_bytes: &[u8], calls: &mut Vec<String>, seen: &mut std::collections::HashSet<String>) {
    let kind = node.kind();

    if kind == "call" {
        if let Some(func_child) = node.child(0) {
            let call_name = match func_child.kind() {
                "identifier" => {
                    func_child.utf8_text(source_bytes).ok().map(|s| s.to_string())
                }
                "attribute" => {
                    // Method call like obj.method()
                    extract_python_attribute_call_name(func_child, source_bytes)
                }
                _ => None,
            };

            if let Some(name) = call_name {
                if !seen.contains(&name) {
                    seen.insert(name.clone());
                    calls.push(name);
                }
            }
        }
    }

    // Recurse
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            collect_python_calls(child, source_bytes, calls, seen);
        }
    }
}

fn extract_python_attribute_call_name(node: tree_sitter::Node, source_bytes: &[u8]) -> Option<String> {
    // For attribute expressions like obj.method, get both parts
    let mut object_name = None;
    let mut attr_name = None;

    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            match child.kind() {
                "identifier" => {
                    if object_name.is_none() {
                        object_name = child.utf8_text(source_bytes).ok().map(|s| s.to_string());
                    } else {
                        attr_name = child.utf8_text(source_bytes).ok().map(|s| s.to_string());
                    }
                }
                "attribute" => {
                    // Nested attribute like a.b.c()
                    object_name = Some(node.utf8_text(source_bytes).ok()?.to_string());
                }
                _ => {}
            }
        }
    }

    match (object_name, attr_name) {
        (Some(obj), Some(attr)) => Some(format!("{}.{}", obj, attr)),
        (Some(obj), None) => Some(obj),
        _ => None,
    }
}

// ============================================================================
// Astro Symbol Extraction
// ============================================================================

/// Extract TypeScript code from Astro frontmatter (between --- delimiters)
fn extract_astro_frontmatter(source: &str) -> Option<(String, usize)> {
    let lines: Vec<&str> = source.lines().collect();

    let mut start_line = None;
    let mut end_line = None;

    for (i, line) in lines.iter().enumerate() {
        if line.trim() == "---" {
            if start_line.is_none() {
                start_line = Some(i);
            } else {
                end_line = Some(i);
                break;
            }
        }
    }

    match (start_line, end_line) {
        (Some(start), Some(end)) if end > start + 1 => {
            let frontmatter = lines[start + 1..end].join("\n");
            Some((frontmatter, start + 2)) // +2 because lines are 1-indexed and we skip ---
        }
        _ => None,
    }
}

/// Extract TypeScript code from <script> tags in Astro files
fn extract_astro_scripts(source: &str) -> Vec<(String, usize)> {
    use regex::Regex;
    let mut scripts = Vec::new();

    let script_regex = Regex::new(r"(?s)<script[^>]*>(.*?)</script>").unwrap();

    for cap in script_regex.captures_iter(source) {
        if let Some(content) = cap.get(1) {
            // Calculate line number
            let prefix = &source[..content.start()];
            let line_number = prefix.matches('\n').count() + 1;
            scripts.push((content.as_str().to_string(), line_number));
        }
    }

    scripts
}

pub fn extract_astro_symbols(file_path: &Path) -> Result<FileSymbols> {
    let source_code = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read file: {}", file_path.display()))?;

    extract_astro_symbols_from_source(&source_code)
}

pub fn extract_astro_symbols_from_source(source_code: &str) -> Result<FileSymbols> {
    let mut all_symbols = FileSymbols::default();
    let ts_language = tree_sitter_typescript::language_typescript();

    // Extract frontmatter symbols
    if let Some((frontmatter, line_offset)) = extract_astro_frontmatter(source_code) {
        if let Ok(mut symbols) = extract_js_symbols_from_source(&frontmatter, ts_language) {
            // Adjust line numbers
            for func in &mut symbols.functions {
                func.line += line_offset - 1;
            }
            for typ in &mut symbols.types {
                typ.line += line_offset - 1;
            }
            for class in &mut symbols.classes {
                class.line += line_offset - 1;
            }
            for var in &mut symbols.variables {
                var.line += line_offset - 1;
            }
            for en in &mut symbols.enums {
                en.line += line_offset - 1;
            }

            all_symbols.functions.extend(symbols.functions);
            all_symbols.types.extend(symbols.types);
            all_symbols.classes.extend(symbols.classes);
            all_symbols.variables.extend(symbols.variables);
            all_symbols.enums.extend(symbols.enums);
        }
    }

    // Extract script tag symbols
    for (script, line_offset) in extract_astro_scripts(source_code) {
        if let Ok(mut symbols) = extract_js_symbols_from_source(&script, ts_language) {
            // Adjust line numbers
            for func in &mut symbols.functions {
                func.line += line_offset - 1;
            }
            for typ in &mut symbols.types {
                typ.line += line_offset - 1;
            }
            for class in &mut symbols.classes {
                class.line += line_offset - 1;
            }
            for var in &mut symbols.variables {
                var.line += line_offset - 1;
            }
            for en in &mut symbols.enums {
                en.line += line_offset - 1;
            }

            all_symbols.functions.extend(symbols.functions);
            all_symbols.types.extend(symbols.types);
            all_symbols.classes.extend(symbols.classes);
            all_symbols.variables.extend(symbols.variables);
            all_symbols.enums.extend(symbols.enums);
        }
    }

    // Sort all by line number
    all_symbols.functions.sort_by_key(|s| s.line);
    all_symbols.types.sort_by_key(|s| s.line);
    all_symbols.classes.sort_by_key(|s| s.line);
    all_symbols.variables.sort_by_key(|s| s.line);
    all_symbols.enums.sort_by_key(|s| s.line);

    Ok(all_symbols)
}

pub fn extract_astro_symbols_with_calls(file_path: &Path) -> Result<FileSymbols> {
    let source_code = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read file: {}", file_path.display()))?;

    extract_astro_symbols_with_calls_from_source(&source_code)
}

pub fn extract_astro_symbols_with_calls_from_source(source_code: &str) -> Result<FileSymbols> {
    let mut all_symbols = FileSymbols::default();
    let ts_language = tree_sitter_typescript::language_typescript();

    // Extract frontmatter symbols with calls
    if let Some((frontmatter, line_offset)) = extract_astro_frontmatter(source_code) {
        if let Ok(mut symbols) = extract_js_symbols_with_calls_from_source(&frontmatter, ts_language) {
            // Adjust line numbers
            for func in &mut symbols.functions {
                func.line += line_offset - 1;
            }
            for typ in &mut symbols.types {
                typ.line += line_offset - 1;
            }
            for class in &mut symbols.classes {
                class.line += line_offset - 1;
            }
            for var in &mut symbols.variables {
                var.line += line_offset - 1;
            }
            for en in &mut symbols.enums {
                en.line += line_offset - 1;
            }

            all_symbols.functions.extend(symbols.functions);
            all_symbols.types.extend(symbols.types);
            all_symbols.classes.extend(symbols.classes);
            all_symbols.variables.extend(symbols.variables);
            all_symbols.enums.extend(symbols.enums);
        }
    }

    // Extract script tag symbols with calls
    for (script, line_offset) in extract_astro_scripts(source_code) {
        if let Ok(mut symbols) = extract_js_symbols_with_calls_from_source(&script, ts_language) {
            // Adjust line numbers
            for func in &mut symbols.functions {
                func.line += line_offset - 1;
            }
            for typ in &mut symbols.types {
                typ.line += line_offset - 1;
            }
            for class in &mut symbols.classes {
                class.line += line_offset - 1;
            }
            for var in &mut symbols.variables {
                var.line += line_offset - 1;
            }
            for en in &mut symbols.enums {
                en.line += line_offset - 1;
            }

            all_symbols.functions.extend(symbols.functions);
            all_symbols.types.extend(symbols.types);
            all_symbols.classes.extend(symbols.classes);
            all_symbols.variables.extend(symbols.variables);
            all_symbols.enums.extend(symbols.enums);
        }
    }

    // Sort all by line number
    all_symbols.functions.sort_by_key(|s| s.line);
    all_symbols.types.sort_by_key(|s| s.line);
    all_symbols.classes.sort_by_key(|s| s.line);
    all_symbols.variables.sort_by_key(|s| s.line);
    all_symbols.enums.sort_by_key(|s| s.line);

    Ok(all_symbols)
}

// ============================================================================
// Main Entry Point
// ============================================================================

pub fn extract_symbols(file_path: &Path) -> Result<FileSymbols> {
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    match ext {
        "js" | "jsx" | "ts" | "tsx" => extract_js_symbols(file_path),
        "rs" => extract_rust_symbols(file_path),
        "py" | "pyi" => extract_python_symbols(file_path),
        "astro" => extract_astro_symbols(file_path),
        _ => Ok(FileSymbols::default()),
    }
}

// ============================================================================
// Enhanced Symbol Extraction with Calls
// ============================================================================

/// Extract symbols with function calls (JS/TS)
pub fn extract_js_symbols_with_calls(file_path: &Path) -> Result<FileSymbols> {
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    let language = get_js_language_for_extension(ext)
        .with_context(|| format!("Unsupported JS extension: {}", ext))?;

    let source_code = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read file: {}", file_path.display()))?;

    extract_js_symbols_with_calls_from_source(&source_code, language)
}

pub fn extract_js_symbols_with_calls_from_source(source_code: &str, language: Language) -> Result<FileSymbols> {
    // First get basic symbols
    let mut symbols = extract_js_symbols_from_source(source_code, language)?;

    // Parse for function calls
    let mut parser = Parser::new();
    parser.set_language(language).context("Failed to set parser language")?;

    let tree = parser.parse(source_code, None).context("Failed to parse source code")?;
    let source_bytes = source_code.as_bytes();

    // Extract calls for each function
    for func in &mut symbols.functions {
        let calls = extract_js_calls_for_function(&tree, source_bytes, func.line);
        func.calls = calls;
    }

    // Extract top-level calls (not inside any function)
    let top_level_calls = extract_js_top_level_calls(&tree, source_bytes);
    if !top_level_calls.is_empty() {
        symbols.functions.push(FunctionSymbol {
            name: "<module>".to_string(),
            line: 1,
            exported: Some(false),
            public: None,
            calls: top_level_calls,
            parameters: Vec::new(),
            return_type: None,
            is_async: None,
            decorators: Vec::new(),
            doc_comment: None,
            complexity: None,
        });
    }

    Ok(symbols)
}

/// Extract function calls at the top level (not inside any function)
fn extract_js_top_level_calls(tree: &tree_sitter::Tree, source_bytes: &[u8]) -> Vec<String> {
    let mut calls = Vec::new();
    let mut seen = std::collections::HashSet::new();

    collect_js_top_level_calls(tree.root_node(), source_bytes, &mut calls, &mut seen, 0);

    calls.sort();
    calls.dedup();
    calls
}

/// Collect calls at top level only (depth 0 = program level)
fn collect_js_top_level_calls(
    node: tree_sitter::Node,
    source_bytes: &[u8],
    calls: &mut Vec<String>,
    seen: &mut std::collections::HashSet<String>,
    depth: usize,
) {
    let kind = node.kind();

    // Skip if we're inside a function - those calls are handled separately
    if matches!(kind, "function_declaration" | "method_definition" | "arrow_function" | "function_expression" | "function_item") {
        return;
    }

    // Collect call at any depth (but we won't recurse into functions)
    if kind == "call_expression" {
        if let Some(func_child) = node.child(0) {
            let call_name = match func_child.kind() {
                "identifier" => {
                    func_child.utf8_text(source_bytes).ok().map(|s| s.to_string())
                }
                "member_expression" => {
                    extract_member_call_name(func_child, source_bytes)
                }
                _ => None,
            };

            if let Some(name) = call_name {
                if !seen.contains(&name) {
                    seen.insert(name.clone());
                    calls.push(name);
                }
            }
        }
    }

    // Recurse into children (but not into functions)
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            collect_js_top_level_calls(child, source_bytes, calls, seen, depth + 1);
        }
    }
}

fn extract_js_calls_for_function(tree: &tree_sitter::Tree, source_bytes: &[u8], func_line: usize) -> Vec<String> {
    let mut calls = Vec::new();
    let mut seen = std::collections::HashSet::new();

    // Find the function node at this line
    if let Some(func_node) = find_function_at_line(tree.root_node(), func_line) {
        collect_js_calls(func_node, source_bytes, &mut calls, &mut seen);
    }

    calls.sort();
    calls.dedup();
    calls
}

fn find_function_at_line(node: tree_sitter::Node, target_line: usize) -> Option<tree_sitter::Node> {
    let kind = node.kind();
    let line = node.start_position().row + 1;

    if matches!(kind, "function_declaration" | "method_definition" | "arrow_function" | "function_expression" | "function_item") {
        if line == target_line {
            return Some(node);
        }
    }

    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if let Some(found) = find_function_at_line(child, target_line) {
                return Some(found);
            }
        }
    }

    None
}

fn collect_js_calls(node: tree_sitter::Node, source_bytes: &[u8], calls: &mut Vec<String>, seen: &mut std::collections::HashSet<String>) {
    let kind = node.kind();

    if kind == "call_expression" {
        // Get the function being called
        if let Some(func_child) = node.child(0) {
            let call_name = match func_child.kind() {
                "identifier" => {
                    func_child.utf8_text(source_bytes).ok().map(|s| s.to_string())
                }
                "member_expression" => {
                    // Get the property name (method being called)
                    extract_member_call_name(func_child, source_bytes)
                }
                _ => None,
            };

            if let Some(name) = call_name {
                if !seen.contains(&name) {
                    seen.insert(name.clone());
                    calls.push(name);
                }
            }
        }
    }

    // Recurse into children
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            collect_js_calls(child, source_bytes, calls, seen);
        }
    }
}

fn extract_member_call_name(node: tree_sitter::Node, source_bytes: &[u8]) -> Option<String> {
    // For member expressions like obj.method(), get both parts
    let mut object_name = None;
    let mut property_name = None;

    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            match child.kind() {
                "identifier" | "this" => {
                    if object_name.is_none() {
                        object_name = child.utf8_text(source_bytes).ok().map(|s| s.to_string());
                    }
                }
                "property_identifier" => {
                    property_name = child.utf8_text(source_bytes).ok().map(|s| s.to_string());
                }
                "member_expression" => {
                    // Nested member expression like a.b.c()
                    object_name = Some(node.utf8_text(source_bytes).ok()?.to_string());
                }
                _ => {}
            }
        }
    }

    match (object_name, property_name) {
        (Some(obj), Some(prop)) => Some(format!("{}.{}", obj, prop)),
        (None, Some(prop)) => Some(prop),
        _ => None,
    }
}

/// Extract symbols with function calls (Rust)
pub fn extract_rust_symbols_with_calls(file_path: &Path) -> Result<FileSymbols> {
    let source_code = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read file: {}", file_path.display()))?;

    extract_rust_symbols_with_calls_from_source(&source_code)
}

pub fn extract_rust_symbols_with_calls_from_source(source_code: &str) -> Result<FileSymbols> {
    let mut symbols = extract_rust_symbols_from_source(source_code)?;

    let language = tree_sitter_rust::language();
    let mut parser = Parser::new();
    parser.set_language(language).context("Failed to set Rust parser language")?;

    let tree = parser.parse(source_code, None).context("Failed to parse Rust source code")?;
    let source_bytes = source_code.as_bytes();

    // Extract calls for each function
    for func in &mut symbols.functions {
        let calls = extract_rust_calls_for_function(&tree, source_bytes, func.line);
        func.calls = calls;
    }

    Ok(symbols)
}

fn extract_rust_calls_for_function(tree: &tree_sitter::Tree, source_bytes: &[u8], func_line: usize) -> Vec<String> {
    let mut calls = Vec::new();
    let mut seen = std::collections::HashSet::new();

    if let Some(func_node) = find_rust_function_at_line(tree.root_node(), func_line) {
        collect_rust_calls(func_node, source_bytes, &mut calls, &mut seen);
    }

    calls.sort();
    calls.dedup();
    calls
}

fn find_rust_function_at_line(node: tree_sitter::Node, target_line: usize) -> Option<tree_sitter::Node> {
    let kind = node.kind();
    let line = node.start_position().row + 1;

    if kind == "function_item" && line == target_line {
        return Some(node);
    }

    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if let Some(found) = find_rust_function_at_line(child, target_line) {
                return Some(found);
            }
        }
    }

    None
}

fn collect_rust_calls(node: tree_sitter::Node, source_bytes: &[u8], calls: &mut Vec<String>, seen: &mut std::collections::HashSet<String>) {
    let kind = node.kind();

    if kind == "call_expression" {
        if let Some(func_child) = node.child(0) {
            let call_name = match func_child.kind() {
                "identifier" => {
                    func_child.utf8_text(source_bytes).ok().map(|s| s.to_string())
                }
                "field_expression" => {
                    // Method call like obj.method()
                    extract_rust_method_call_name(func_child, source_bytes)
                }
                "scoped_identifier" => {
                    // Scoped call like Module::function()
                    func_child.utf8_text(source_bytes).ok().map(|s| s.to_string())
                }
                _ => None,
            };

            if let Some(name) = call_name {
                if !seen.contains(&name) {
                    seen.insert(name.clone());
                    calls.push(name);
                }
            }
        }
    }

    // Also check for macro invocations
    if kind == "macro_invocation" {
        if let Some(macro_child) = node.child(0) {
            if let Ok(name) = macro_child.utf8_text(source_bytes) {
                let macro_name = format!("{}!", name);
                if !seen.contains(&macro_name) {
                    seen.insert(macro_name.clone());
                    calls.push(macro_name);
                }
            }
        }
    }

    // Recurse
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            collect_rust_calls(child, source_bytes, calls, seen);
        }
    }
}

fn extract_rust_method_call_name(node: tree_sitter::Node, source_bytes: &[u8]) -> Option<String> {
    // For field expressions like obj.method, get the method name
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if child.kind() == "field_identifier" {
                return child.utf8_text(source_bytes).ok().map(|s| s.to_string());
            }
        }
    }
    None
}

/// Extract symbols with calls - main entry point
pub fn extract_symbols_with_calls(file_path: &Path) -> Result<FileSymbols> {
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    match ext {
        "js" | "jsx" | "ts" | "tsx" => extract_js_symbols_with_calls(file_path),
        "rs" => extract_rust_symbols_with_calls(file_path),
        "py" | "pyi" => extract_python_symbols_with_calls(file_path),
        "astro" => extract_astro_symbols_with_calls(file_path),
        _ => Ok(FileSymbols::default()),
    }
}
