use anyhow::{Context, Result};
use regex::Regex;
use std::fs;
use std::path::Path;
use tree_sitter::{Language, Parser, Query, QueryCursor};

#[derive(Debug, Clone, PartialEq)]
pub enum ImportKind {
    /// Standard import (JS/TS import, Rust use)
    Import,
    /// Rust module declaration (mod name)
    ModDeclaration,
}

#[derive(Debug, Clone)]
pub struct Import {
    pub source: String,
    pub is_external: bool,
    pub line: usize,
    pub kind: ImportKind,
}

impl Import {
    fn new(source: String, line: usize) -> Self {
        let is_external = !source.starts_with('.')
            && !source.starts_with('/')
            && !source.starts_with("crate::")
            && !source.starts_with("super::")
            && !source.starts_with("self::");
        Self {
            source,
            is_external,
            line,
            kind: ImportKind::Import,
        }
    }

    fn new_rust(source: String, line: usize, kind: ImportKind) -> Self {
        let is_external = is_rust_external(&source);
        Self {
            source,
            is_external,
            line,
            kind,
        }
    }
}

/// Check if a Rust import is external (not crate/super/self)
fn is_rust_external(source: &str) -> bool {
    !source.starts_with("crate::")
        && !source.starts_with("super::")
        && !source.starts_with("self::")
        && !source.starts_with("crate")
        && !source.starts_with("super")
        && !source.starts_with("self")
}

// ============================================================================
// JS/TS Parser
// ============================================================================

/// Tree-sitter query to capture import sources in JS/TS
const JS_IMPORT_QUERY: &str = r#"
(import_statement
  source: (string) @import_source)

(call_expression
  function: (identifier) @func_name
  arguments: (arguments (string) @require_source)
  (#eq? @func_name "require"))

(call_expression
  function: (import)
  arguments: (arguments (string) @dynamic_import_source))
"#;

fn get_js_language_for_extension(ext: &str) -> Option<Language> {
    match ext {
        "js" | "jsx" => Some(tree_sitter_javascript::language()),
        "ts" => Some(tree_sitter_typescript::language_typescript()),
        "tsx" => Some(tree_sitter_typescript::language_tsx()),
        _ => None,
    }
}

/// Extract imports from JS/TS source code
pub fn extract_js_imports_from_source(source_code: &str, language: Language) -> Result<Vec<Import>> {
    let mut parser = Parser::new();
    parser
        .set_language(language)
        .context("Failed to set parser language")?;

    let tree = parser
        .parse(source_code, None)
        .context("Failed to parse source code (syntax error)")?;

    let query = Query::new(language, JS_IMPORT_QUERY)
        .context("Failed to compile tree-sitter query")?;

    let mut cursor = QueryCursor::new();
    let mut imports = Vec::new();

    let source_bytes = source_code.as_bytes();

    for match_ in cursor.matches(&query, tree.root_node(), source_bytes) {
        for capture in match_.captures {
            let capture_name = &query.capture_names()[capture.index as usize];

            // Only process source captures, not function names
            if capture_name == "func_name" {
                continue;
            }

            let node = capture.node;
            let text = node
                .utf8_text(source_bytes)
                .context("Failed to extract node text")?;

            // Remove quotes from the string literal
            let source = text
                .trim_matches(|c| c == '"' || c == '\'' || c == '`')
                .to_string();

            let line = node.start_position().row + 1;
            imports.push(Import::new(source, line));
        }
    }

    imports.sort_by_key(|i| i.line);
    Ok(imports)
}

// ============================================================================
// Rust Parser
// ============================================================================

/// Tree-sitter query to capture use statements and mod declarations in Rust
const RUST_IMPORT_QUERY: &str = r#"
(use_declaration
  argument: (scoped_identifier) @use_path)

(use_declaration
  argument: (use_as_clause
    path: (scoped_identifier) @use_path))

(use_declaration
  argument: (scoped_use_list
    path: (scoped_identifier) @use_path))

(use_declaration
  argument: (scoped_use_list
    path: (identifier) @use_path))

(use_declaration
  argument: (use_wildcard
    (scoped_identifier) @use_path))

(use_declaration
  argument: (identifier) @use_path)

(use_declaration
  argument: (use_as_clause
    path: (identifier) @use_path))

(mod_item
  name: (identifier) @mod_name)

(extern_crate_declaration
  name: (identifier) @extern_crate)
"#;

/// Extract imports from Rust source code
pub fn extract_rust_imports_from_source(source_code: &str) -> Result<Vec<Import>> {
    let language = tree_sitter_rust::language();

    let mut parser = Parser::new();
    parser
        .set_language(language)
        .context("Failed to set Rust parser language")?;

    let tree = parser
        .parse(source_code, None)
        .context("Failed to parse Rust source code")?;

    let query = Query::new(language, RUST_IMPORT_QUERY)
        .context("Failed to compile Rust tree-sitter query")?;

    let mut cursor = QueryCursor::new();
    let mut imports = Vec::new();

    let source_bytes = source_code.as_bytes();

    for match_ in cursor.matches(&query, tree.root_node(), source_bytes) {
        for capture in match_.captures {
            let capture_name = &query.capture_names()[capture.index as usize];
            let node = capture.node;
            let text = node
                .utf8_text(source_bytes)
                .context("Failed to extract node text")?
                .to_string();

            let line = node.start_position().row + 1;

            match capture_name.as_str() {
                "use_path" => {
                    // Convert :: to Rust-style path
                    imports.push(Import::new_rust(text, line, ImportKind::Import));
                }
                "mod_name" => {
                    // mod declaration - store just the module name, resolver will find the file
                    let mut import = Import::new_rust(text, line, ImportKind::ModDeclaration);
                    import.is_external = false; // mod declarations are always internal
                    imports.push(import);
                }
                "extern_crate" => {
                    // extern crate is external
                    let mut import = Import::new_rust(text, line, ImportKind::Import);
                    import.is_external = true;
                    imports.push(import);
                }
                _ => {}
            }
        }
    }

    imports.sort_by_key(|i| i.line);
    Ok(imports)
}

// ============================================================================
// Python Parser
// ============================================================================

/// Tree-sitter query to capture imports in Python
const PYTHON_IMPORT_QUERY: &str = r#"
(import_statement
  name: (dotted_name) @import_module)

(import_statement
  name: (aliased_import
    name: (dotted_name) @import_module))

(import_from_statement
  module_name: (dotted_name) @from_module)

(import_from_statement
  module_name: (relative_import) @relative_import)
"#;

/// Extract imports from Python source code
pub fn extract_python_imports_from_source(source_code: &str) -> Result<Vec<Import>> {
    let language = tree_sitter_python::language();

    let mut parser = Parser::new();
    parser
        .set_language(language)
        .context("Failed to set Python parser language")?;

    let tree = parser
        .parse(source_code, None)
        .context("Failed to parse Python source code")?;

    let query = Query::new(language, PYTHON_IMPORT_QUERY)
        .context("Failed to compile Python tree-sitter query")?;

    let mut cursor = QueryCursor::new();
    let mut imports = Vec::new();

    let source_bytes = source_code.as_bytes();

    for match_ in cursor.matches(&query, tree.root_node(), source_bytes) {
        for capture in match_.captures {
            let capture_name = &query.capture_names()[capture.index as usize];
            let node = capture.node;
            let text = node
                .utf8_text(source_bytes)
                .context("Failed to extract node text")?
                .to_string();

            let line = node.start_position().row + 1;

            match capture_name.as_str() {
                "import_module" | "from_module" => {
                    let is_external = is_python_external(&text);
                    imports.push(Import {
                        source: text,
                        is_external,
                        line,
                        kind: ImportKind::Import,
                    });
                }
                "relative_import" => {
                    // Relative imports like ".", "..", "...module"
                    imports.push(Import {
                        source: text,
                        is_external: false,
                        line,
                        kind: ImportKind::Import,
                    });
                }
                _ => {}
            }
        }
    }

    imports.sort_by_key(|i| i.line);
    imports.dedup_by(|a, b| a.source == b.source && a.line == b.line);
    Ok(imports)
}

/// Check if a Python import is external (not relative)
fn is_python_external(source: &str) -> bool {
    !source.starts_with('.')
}

// ============================================================================
// Astro Parser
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

/// Extract imports from Astro file
pub fn extract_astro_imports(source_code: &str) -> Result<Vec<Import>> {
    let mut all_imports = Vec::new();
    let ts_language = tree_sitter_typescript::language_typescript();

    // Extract frontmatter imports
    if let Some((frontmatter, line_offset)) = extract_astro_frontmatter(source_code) {
        if let Ok(mut imports) = extract_js_imports_from_source(&frontmatter, ts_language) {
            // Adjust line numbers
            for import in &mut imports {
                import.line += line_offset - 1;
            }
            all_imports.extend(imports);
        }
    }

    // Extract script tag imports
    for (script, line_offset) in extract_astro_scripts(source_code) {
        if let Ok(mut imports) = extract_js_imports_from_source(&script, ts_language) {
            // Adjust line numbers
            for import in &mut imports {
                import.line += line_offset - 1;
            }
            all_imports.extend(imports);
        }
    }

    all_imports.sort_by_key(|i| i.line);
    Ok(all_imports)
}

// ============================================================================
// Main Entry Point
// ============================================================================

/// Detect file type and extract imports accordingly
pub fn extract_imports(file_path: &Path) -> Result<Vec<Import>> {
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    let source_code = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read file: {}", file_path.display()))?;

    match ext {
        "js" | "jsx" | "ts" | "tsx" => {
            let language = get_js_language_for_extension(ext)
                .with_context(|| format!("Unsupported JS extension: {}", ext))?;
            extract_js_imports_from_source(&source_code, language)
        }
        "rs" => extract_rust_imports_from_source(&source_code),
        "py" | "pyi" => extract_python_imports_from_source(&source_code),
        "astro" => extract_astro_imports(&source_code),
        _ => Ok(Vec::new()),
    }
}

/// Extract imports from source code string - for backwards compatibility
pub fn extract_imports_from_source(source_code: &str, language: Language) -> Result<Vec<Import>> {
    extract_js_imports_from_source(source_code, language)
}

// ============================================================================
// Helper Functions for External Use
// ============================================================================

/// Check if an import is a Rust standard library import
pub fn is_rust_std_import(source: &str) -> bool {
    source.starts_with("std::")
        || source.starts_with("core::")
        || source.starts_with("alloc::")
        || source == "std"
        || source == "core"
        || source == "alloc"
}

/// Get the module path from a Rust use statement for resolution
pub fn get_rust_module_path(source: &str) -> Option<String> {
    if source.starts_with("crate::") {
        Some(source.strip_prefix("crate::").unwrap().to_string())
    } else if source.starts_with("super::") {
        Some(source.to_string())
    } else if source.starts_with("self::") {
        Some(source.strip_prefix("self::").unwrap().to_string())
    } else {
        None
    }
}
