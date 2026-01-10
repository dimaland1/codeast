use anyhow::{Context, Result};
use serde::Serialize;
use std::fs;
use std::path::Path;
use tree_sitter::{Language, Node, Parser};

// ============================================================================
// Complexity Metrics Types
// ============================================================================

#[derive(Debug, Clone, Serialize, Default)]
pub struct ComplexityMetrics {
    pub cyclomatic: u32,
    pub cognitive: u32,
    pub max_nesting: u32,
    pub lines_of_code: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct FunctionComplexity {
    pub name: String,
    pub line: usize,
    pub metrics: ComplexityMetrics,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct FileComplexity {
    pub functions: Vec<FunctionComplexity>,
    pub file_metrics: ComplexityMetrics,
}

// ============================================================================
// JS/TS Complexity Calculation
// ============================================================================

fn get_js_language_for_extension(ext: &str) -> Option<Language> {
    match ext {
        "js" | "jsx" => Some(tree_sitter_javascript::language()),
        "ts" => Some(tree_sitter_typescript::language_typescript()),
        "tsx" => Some(tree_sitter_typescript::language_tsx()),
        _ => None,
    }
}

pub fn calculate_js_complexity(file_path: &Path) -> Result<FileComplexity> {
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    let language = get_js_language_for_extension(ext)
        .with_context(|| format!("Unsupported JS extension: {}", ext))?;

    let source_code = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read file: {}", file_path.display()))?;

    calculate_js_complexity_from_source(&source_code, language)
}

pub fn calculate_js_complexity_from_source(source_code: &str, language: Language) -> Result<FileComplexity> {
    let mut parser = Parser::new();
    parser
        .set_language(language)
        .context("Failed to set parser language")?;

    let tree = parser
        .parse(source_code, None)
        .context("Failed to parse source code")?;

    let mut file_complexity = FileComplexity::default();
    let lines: Vec<&str> = source_code.lines().collect();
    let source_bytes = source_code.as_bytes();

    // Find all function nodes and calculate their complexity
    find_js_functions(tree.root_node(), &lines, source_bytes, &mut file_complexity);

    // Calculate file-level metrics
    file_complexity.file_metrics = calculate_node_complexity_js(tree.root_node(), &lines, source_bytes, 0);

    Ok(file_complexity)
}

fn find_js_functions(node: Node, lines: &[&str], source_bytes: &[u8], file_complexity: &mut FileComplexity) {
    let kind = node.kind();

    // Check if this is a function node
    if matches!(kind, "function_declaration" | "method_definition" | "arrow_function" | "function_expression" | "function") {
        let name = extract_js_function_name(node, source_bytes);
        let line = node.start_position().row + 1;
        let metrics = calculate_node_complexity_js(node, lines, source_bytes, 0);

        file_complexity.functions.push(FunctionComplexity {
            name,
            line,
            metrics,
        });
    }

    // Recurse into children
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            find_js_functions(child, lines, source_bytes, file_complexity);
        }
    }
}

fn extract_js_function_name(node: Node, source_bytes: &[u8]) -> String {
    // Try to find the function name
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if child.kind() == "identifier" || child.kind() == "property_identifier" {
                if let Ok(name) = child.utf8_text(source_bytes) {
                    if !name.is_empty() {
                        return name.to_string();
                    }
                }
            }
        }
    }

    // For arrow functions, check parent for variable name
    if let Some(parent) = node.parent() {
        if parent.kind() == "variable_declarator" {
            for i in 0..parent.child_count() {
                if let Some(child) = parent.child(i) {
                    if child.kind() == "identifier" {
                        if let Ok(name) = child.utf8_text(source_bytes) {
                            return name.to_string();
                        }
                    }
                }
            }
        }
    }

    "<anonymous>".to_string()
}

fn calculate_node_complexity_js(node: Node, lines: &[&str], source_bytes: &[u8], depth: u32) -> ComplexityMetrics {
    let mut metrics = ComplexityMetrics {
        cyclomatic: 1, // Base complexity
        cognitive: 0,
        max_nesting: depth,
        lines_of_code: 0,
    };

    calculate_js_complexity_recursive(node, lines, source_bytes, depth, &mut metrics);

    // Calculate LOC
    let start_line = node.start_position().row;
    let end_line = node.end_position().row;
    metrics.lines_of_code = count_non_empty_lines(lines, start_line, end_line);

    metrics
}

fn calculate_js_complexity_recursive(node: Node, lines: &[&str], source_bytes: &[u8], depth: u32, metrics: &mut ComplexityMetrics) {
    let kind = node.kind();

    // Update max nesting
    if depth > metrics.max_nesting {
        metrics.max_nesting = depth;
    }

    // Count decision points for cyclomatic complexity
    let is_decision_point = matches!(
        kind,
        "if_statement"
            | "else_clause"
            | "while_statement"
            | "for_statement"
            | "for_in_statement"
            | "do_statement"
            | "switch_case"
            | "catch_clause"
            | "ternary_expression"
            | "conditional_expression"
    );

    if is_decision_point {
        metrics.cyclomatic += 1;
    }

    // Count logical operators
    if kind == "binary_expression" {
        for i in 0..node.child_count() {
            if let Some(child) = node.child(i) {
                if let Ok(text) = child.utf8_text(source_bytes) {
                    if text == "&&" || text == "||" {
                        metrics.cyclomatic += 1;
                    }
                }
            }
        }
    }

    // Cognitive complexity: add nesting penalty for control structures
    let adds_nesting = matches!(
        kind,
        "if_statement"
            | "while_statement"
            | "for_statement"
            | "for_in_statement"
            | "do_statement"
            | "switch_statement"
            | "try_statement"
    );

    if adds_nesting {
        metrics.cognitive += 1 + depth; // Base + nesting penalty
    }

    // Recurse into children
    let new_depth = if adds_nesting { depth + 1 } else { depth };
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            calculate_js_complexity_recursive(child, lines, source_bytes, new_depth, metrics);
        }
    }
}

// ============================================================================
// Rust Complexity Calculation
// ============================================================================

pub fn calculate_rust_complexity(file_path: &Path) -> Result<FileComplexity> {
    let source_code = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read file: {}", file_path.display()))?;

    calculate_rust_complexity_from_source(&source_code)
}

pub fn calculate_rust_complexity_from_source(source_code: &str) -> Result<FileComplexity> {
    let language = tree_sitter_rust::language();

    let mut parser = Parser::new();
    parser
        .set_language(language)
        .context("Failed to set Rust parser language")?;

    let tree = parser
        .parse(source_code, None)
        .context("Failed to parse Rust source code")?;

    let mut file_complexity = FileComplexity::default();
    let lines: Vec<&str> = source_code.lines().collect();
    let source_bytes = source_code.as_bytes();

    // Find all function nodes
    find_rust_functions(tree.root_node(), &lines, source_bytes, &mut file_complexity);

    // Calculate file-level metrics
    file_complexity.file_metrics = calculate_node_complexity_rust(tree.root_node(), &lines, source_bytes, 0);

    Ok(file_complexity)
}

fn find_rust_functions(node: Node, lines: &[&str], source_bytes: &[u8], file_complexity: &mut FileComplexity) {
    let kind = node.kind();

    if kind == "function_item" {
        let name = extract_rust_function_name(node, source_bytes);
        let line = node.start_position().row + 1;
        let metrics = calculate_node_complexity_rust(node, lines, source_bytes, 0);

        file_complexity.functions.push(FunctionComplexity {
            name,
            line,
            metrics,
        });
    }

    // Recurse into children (but not into nested functions for finding)
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            find_rust_functions(child, lines, source_bytes, file_complexity);
        }
    }
}

fn extract_rust_function_name(node: Node, source_bytes: &[u8]) -> String {
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if child.kind() == "identifier" {
                if let Ok(name) = child.utf8_text(source_bytes) {
                    return name.to_string();
                }
            }
        }
    }
    "<unknown>".to_string()
}

fn calculate_node_complexity_rust(node: Node, lines: &[&str], source_bytes: &[u8], depth: u32) -> ComplexityMetrics {
    let mut metrics = ComplexityMetrics {
        cyclomatic: 1,
        cognitive: 0,
        max_nesting: depth,
        lines_of_code: 0,
    };

    calculate_rust_complexity_recursive(node, lines, source_bytes, depth, &mut metrics);

    // Calculate LOC
    let start_line = node.start_position().row;
    let end_line = node.end_position().row;
    metrics.lines_of_code = count_non_empty_lines(lines, start_line, end_line);

    metrics
}

fn calculate_rust_complexity_recursive(node: Node, lines: &[&str], source_bytes: &[u8], depth: u32, metrics: &mut ComplexityMetrics) {
    let kind = node.kind();

    if depth > metrics.max_nesting {
        metrics.max_nesting = depth;
    }

    // Cyclomatic complexity decision points
    let is_decision_point = matches!(
        kind,
        "if_expression"
            | "else_clause"
            | "while_expression"
            | "for_expression"
            | "loop_expression"
            | "match_arm"
    );

    if is_decision_point {
        metrics.cyclomatic += 1;
    }

    // Count logical operators in binary expressions
    if kind == "binary_expression" {
        for i in 0..node.child_count() {
            if let Some(child) = node.child(i) {
                if let Ok(text) = child.utf8_text(source_bytes) {
                    if text == "&&" || text == "||" {
                        metrics.cyclomatic += 1;
                    }
                }
            }
        }
    }

    // Cognitive complexity
    let adds_nesting = matches!(
        kind,
        "if_expression"
            | "while_expression"
            | "for_expression"
            | "loop_expression"
            | "match_expression"
    );

    if adds_nesting {
        metrics.cognitive += 1 + depth;
    }

    // Recurse
    let new_depth = if adds_nesting { depth + 1 } else { depth };
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            calculate_rust_complexity_recursive(child, lines, source_bytes, new_depth, metrics);
        }
    }
}

// ============================================================================
// Python Complexity Calculation
// ============================================================================

pub fn calculate_python_complexity(file_path: &Path) -> Result<FileComplexity> {
    let source_code = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read file: {}", file_path.display()))?;

    calculate_python_complexity_from_source(&source_code)
}

pub fn calculate_python_complexity_from_source(source_code: &str) -> Result<FileComplexity> {
    let language = tree_sitter_python::language();

    let mut parser = Parser::new();
    parser
        .set_language(language)
        .context("Failed to set Python parser language")?;

    let tree = parser
        .parse(source_code, None)
        .context("Failed to parse Python source code")?;

    let mut file_complexity = FileComplexity::default();
    let lines: Vec<&str> = source_code.lines().collect();
    let source_bytes = source_code.as_bytes();

    // Find all function nodes
    find_python_functions(tree.root_node(), &lines, source_bytes, &mut file_complexity);

    // Calculate file-level metrics
    file_complexity.file_metrics = calculate_node_complexity_python(tree.root_node(), &lines, source_bytes, 0);

    Ok(file_complexity)
}

fn find_python_functions(node: Node, lines: &[&str], source_bytes: &[u8], file_complexity: &mut FileComplexity) {
    let kind = node.kind();

    if kind == "function_definition" {
        let name = extract_python_function_name(node, source_bytes);
        let line = node.start_position().row + 1;
        let metrics = calculate_node_complexity_python(node, lines, source_bytes, 0);

        file_complexity.functions.push(FunctionComplexity {
            name,
            line,
            metrics,
        });
    }

    // Recurse into children
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            find_python_functions(child, lines, source_bytes, file_complexity);
        }
    }
}

fn extract_python_function_name(node: Node, source_bytes: &[u8]) -> String {
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if child.kind() == "identifier" {
                if let Ok(name) = child.utf8_text(source_bytes) {
                    return name.to_string();
                }
            }
        }
    }
    "<unknown>".to_string()
}

fn calculate_node_complexity_python(node: Node, lines: &[&str], source_bytes: &[u8], depth: u32) -> ComplexityMetrics {
    let mut metrics = ComplexityMetrics {
        cyclomatic: 1,
        cognitive: 0,
        max_nesting: depth,
        lines_of_code: 0,
    };

    calculate_python_complexity_recursive(node, lines, source_bytes, depth, &mut metrics);

    // Calculate LOC
    let start_line = node.start_position().row;
    let end_line = node.end_position().row;
    metrics.lines_of_code = count_non_empty_lines_python(lines, start_line, end_line);

    metrics
}

fn calculate_python_complexity_recursive(node: Node, lines: &[&str], source_bytes: &[u8], depth: u32, metrics: &mut ComplexityMetrics) {
    let kind = node.kind();

    if depth > metrics.max_nesting {
        metrics.max_nesting = depth;
    }

    // Cyclomatic complexity decision points
    let is_decision_point = matches!(
        kind,
        "if_statement"
            | "elif_clause"
            | "for_statement"
            | "while_statement"
            | "except_clause"
            | "with_statement"
            | "match_statement"
            | "case_clause"
            | "conditional_expression"  // ternary: x if cond else y
    );

    if is_decision_point {
        metrics.cyclomatic += 1;
    }

    // Count logical operators (and, or)
    if kind == "boolean_operator" {
        for i in 0..node.child_count() {
            if let Some(child) = node.child(i) {
                if let Ok(text) = child.utf8_text(source_bytes) {
                    if text == "and" || text == "or" {
                        metrics.cyclomatic += 1;
                    }
                }
            }
        }
    }

    // Cognitive complexity
    let adds_nesting = matches!(
        kind,
        "if_statement"
            | "for_statement"
            | "while_statement"
            | "try_statement"
            | "with_statement"
            | "match_statement"
    );

    if adds_nesting {
        metrics.cognitive += 1 + depth;
    }

    // Recurse
    let new_depth = if adds_nesting { depth + 1 } else { depth };
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            calculate_python_complexity_recursive(child, lines, source_bytes, new_depth, metrics);
        }
    }
}

fn count_non_empty_lines_python(lines: &[&str], start: usize, end: usize) -> u32 {
    if lines.is_empty() {
        return 0;
    }
    let mut count = 0;
    let end_idx = end.min(lines.len().saturating_sub(1));
    if start > end_idx {
        return 0;
    }
    for i in start..=end_idx {
        let line = lines[i].trim();
        // Skip empty lines, comments, and docstrings
        if !line.is_empty() && !line.starts_with('#') && !line.starts_with("\"\"\"") && !line.starts_with("'''") {
            count += 1;
        }
    }
    count
}

// ============================================================================
// Utility Functions
// ============================================================================

fn count_non_empty_lines(lines: &[&str], start: usize, end: usize) -> u32 {
    if lines.is_empty() {
        return 0;
    }
    let mut count = 0;
    let end_idx = end.min(lines.len().saturating_sub(1));
    if start > end_idx {
        return 0;
    }
    for i in start..=end_idx {
        let line = lines[i].trim();
        if !line.is_empty() && !line.starts_with("//") && !line.starts_with("/*") {
            count += 1;
        }
    }
    count
}

// ============================================================================
// Main Entry Point
// ============================================================================

pub fn calculate_complexity(file_path: &Path) -> Result<FileComplexity> {
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    match ext {
        "js" | "jsx" | "ts" | "tsx" => calculate_js_complexity(file_path),
        "rs" => calculate_rust_complexity(file_path),
        "py" | "pyi" => calculate_python_complexity(file_path),
        _ => Ok(FileComplexity::default()),
    }
}
