use anyhow::{Context, Result};
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::Path;
use tree_sitter::{Language, Node, Parser};

/// Normalize Windows paths by removing the \\?\ prefix added by canonicalize()
fn normalize_path(path: &str) -> String {
    // Remove Windows extended path prefix
    if path.starts_with(r"\\?\") {
        path[4..].to_string()
    } else {
        path.to_string()
    }
}

// ============================================================================
// Duplicate Detection Types
// ============================================================================

#[derive(Debug, Clone, Serialize)]
pub struct DuplicateBlock {
    pub file1: String,
    pub file2: String,
    pub line1: usize,
    pub line2: usize,
    pub name1: String,
    pub name2: String,
    pub lines: usize,
    pub similarity: f32,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct DuplicateReport {
    pub duplicates: Vec<DuplicateBlock>,
    pub total_duplicated_lines: usize,
    pub duplication_ratio: f32,
}

#[derive(Debug, Clone)]
pub struct FunctionFingerprint {
    file: String,
    name: String,
    line: usize,
    lines: usize,
    hash: u64,
    structure: String,
}

// ============================================================================
// AST Hashing for Duplicate Detection
// ============================================================================

fn get_js_language_for_extension(ext: &str) -> Option<Language> {
    match ext {
        "js" | "jsx" => Some(tree_sitter_javascript::language()),
        "ts" => Some(tree_sitter_typescript::language_typescript()),
        "tsx" => Some(tree_sitter_typescript::language_tsx()),
        _ => None,
    }
}

/// Extract function fingerprints from a JS/TS file
pub fn extract_js_fingerprints(file_path: &Path) -> Result<Vec<FunctionFingerprint>> {
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    let language = get_js_language_for_extension(ext)
        .with_context(|| format!("Unsupported JS extension: {}", ext))?;

    let source_code = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read file: {}", file_path.display()))?;

    let file_name = normalize_path(&file_path.to_string_lossy());
    extract_js_fingerprints_from_source(&source_code, language, &file_name)
}

pub fn extract_js_fingerprints_from_source(
    source_code: &str,
    language: Language,
    file_name: &str,
) -> Result<Vec<FunctionFingerprint>> {
    let mut parser = Parser::new();
    parser
        .set_language(language)
        .context("Failed to set parser language")?;

    let tree = parser
        .parse(source_code, None)
        .context("Failed to parse source code")?;

    let source_bytes = source_code.as_bytes();
    let mut fingerprints = Vec::new();

    collect_js_function_fingerprints(
        tree.root_node(),
        source_bytes,
        file_name,
        &mut fingerprints,
    );

    Ok(fingerprints)
}

fn collect_js_function_fingerprints(
    node: Node,
    source_bytes: &[u8],
    file_name: &str,
    fingerprints: &mut Vec<FunctionFingerprint>,
) {
    let kind = node.kind();

    if matches!(
        kind,
        "function_declaration" | "method_definition" | "arrow_function" | "function_expression"
    ) {
        let name = extract_js_function_name(node, source_bytes);
        let line = node.start_position().row + 1;
        let end_line = node.end_position().row + 1;
        let lines = end_line.saturating_sub(line) + 1;

        // Only consider functions with at least 3 lines
        if lines >= 3 {
            let structure = normalize_ast_structure(node, source_bytes);
            let hash = hash_string(&structure);

            fingerprints.push(FunctionFingerprint {
                file: file_name.to_string(),
                name,
                line,
                lines,
                hash,
                structure,
            });
        }
    }

    // Recurse into children
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            collect_js_function_fingerprints(child, source_bytes, file_name, fingerprints);
        }
    }
}

fn extract_js_function_name(node: Node, source_bytes: &[u8]) -> String {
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

/// Extract function fingerprints from a Rust file
pub fn extract_rust_fingerprints(file_path: &Path) -> Result<Vec<FunctionFingerprint>> {
    let source_code = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read file: {}", file_path.display()))?;

    let file_name = normalize_path(&file_path.to_string_lossy());
    extract_rust_fingerprints_from_source(&source_code, &file_name)
}

pub fn extract_rust_fingerprints_from_source(
    source_code: &str,
    file_name: &str,
) -> Result<Vec<FunctionFingerprint>> {
    let language = tree_sitter_rust::language();

    let mut parser = Parser::new();
    parser
        .set_language(language)
        .context("Failed to set Rust parser language")?;

    let tree = parser
        .parse(source_code, None)
        .context("Failed to parse Rust source code")?;

    let source_bytes = source_code.as_bytes();
    let mut fingerprints = Vec::new();

    collect_rust_function_fingerprints(
        tree.root_node(),
        source_bytes,
        file_name,
        &mut fingerprints,
    );

    Ok(fingerprints)
}

fn collect_rust_function_fingerprints(
    node: Node,
    source_bytes: &[u8],
    file_name: &str,
    fingerprints: &mut Vec<FunctionFingerprint>,
) {
    let kind = node.kind();

    if kind == "function_item" {
        let name = extract_rust_function_name(node, source_bytes);
        let line = node.start_position().row + 1;
        let end_line = node.end_position().row + 1;
        let lines = end_line.saturating_sub(line) + 1;

        // Only consider functions with at least 3 lines
        if lines >= 3 {
            let structure = normalize_ast_structure(node, source_bytes);
            let hash = hash_string(&structure);

            fingerprints.push(FunctionFingerprint {
                file: file_name.to_string(),
                name,
                line,
                lines,
                hash,
                structure,
            });
        }
    }

    // Recurse into children
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            collect_rust_function_fingerprints(child, source_bytes, file_name, fingerprints);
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

// ============================================================================
// AST Normalization
// ============================================================================

/// Normalize AST structure for comparison
/// - Replace identifiers with placeholders
/// - Keep structure (node types) intact
fn normalize_ast_structure(node: Node, source_bytes: &[u8]) -> String {
    let mut result = String::new();
    normalize_node(&mut result, node, source_bytes, 0);
    result
}

fn normalize_node(result: &mut String, node: Node, source_bytes: &[u8], depth: usize) {
    let kind = node.kind();

    // Skip certain node types that don't contribute to structure
    if matches!(kind, "comment" | "line_comment" | "block_comment") {
        return;
    }

    // Replace identifiers with placeholder
    let normalized_kind = match kind {
        "identifier" | "property_identifier" | "field_identifier" | "type_identifier" => "ID",
        "string" | "string_literal" | "template_string" => "STR",
        "number" | "integer_literal" | "float_literal" => "NUM",
        _ => kind,
    };

    // Indent for depth (helps with structure comparison)
    for _ in 0..depth {
        result.push_str("  ");
    }
    result.push_str(normalized_kind);
    result.push('\n');

    // Recurse into children
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            normalize_node(result, child, source_bytes, depth + 1);
        }
    }
}

fn hash_string(s: &str) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    let mut hasher = DefaultHasher::new();
    s.hash(&mut hasher);
    hasher.finish()
}

// ============================================================================
// Duplicate Detection
// ============================================================================

/// Find duplicates within a single file
pub fn find_duplicates_in_file(file_path: &Path) -> Result<DuplicateReport> {
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    let fingerprints = match ext {
        "js" | "jsx" | "ts" | "tsx" => extract_js_fingerprints(file_path)?,
        "rs" => extract_rust_fingerprints(file_path)?,
        _ => return Ok(DuplicateReport::default()),
    };

    find_duplicates_in_fingerprints(&fingerprints)
}

/// Find duplicates from source code
pub fn find_duplicates_in_js_source(source_code: &str, language: Language) -> Result<DuplicateReport> {
    let fingerprints = extract_js_fingerprints_from_source(source_code, language, "source")?;
    find_duplicates_in_fingerprints(&fingerprints)
}

pub fn find_duplicates_in_rust_source(source_code: &str) -> Result<DuplicateReport> {
    let fingerprints = extract_rust_fingerprints_from_source(source_code, "source")?;
    find_duplicates_in_fingerprints(&fingerprints)
}

/// Find duplicates across multiple files
pub fn find_duplicates_across_files(file_paths: &[&Path]) -> Result<DuplicateReport> {
    let mut all_fingerprints = Vec::new();

    for file_path in file_paths {
        let ext = file_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");

        let fingerprints = match ext {
            "js" | "jsx" | "ts" | "tsx" => extract_js_fingerprints(file_path)?,
            "rs" => extract_rust_fingerprints(file_path)?,
            _ => continue,
        };

        all_fingerprints.extend(fingerprints);
    }

    find_duplicates_in_fingerprints(&all_fingerprints)
}

fn find_duplicates_in_fingerprints(fingerprints: &[FunctionFingerprint]) -> Result<DuplicateReport> {
    let mut duplicates = Vec::new();
    let mut hash_groups: HashMap<u64, Vec<&FunctionFingerprint>> = HashMap::new();

    // Group by hash
    for fp in fingerprints {
        hash_groups.entry(fp.hash).or_default().push(fp);
    }

    // Find exact duplicates (same hash)
    for (_hash, group) in hash_groups.iter() {
        if group.len() > 1 {
            // Compare all pairs in the group
            for i in 0..group.len() {
                for j in (i + 1)..group.len() {
                    let fp1 = group[i];
                    let fp2 = group[j];

                    // Skip if same function in same file
                    if fp1.file == fp2.file && fp1.line == fp2.line {
                        continue;
                    }

                    duplicates.push(DuplicateBlock {
                        file1: fp1.file.clone(),
                        file2: fp2.file.clone(),
                        line1: fp1.line,
                        line2: fp2.line,
                        name1: fp1.name.clone(),
                        name2: fp2.name.clone(),
                        lines: fp1.lines.max(fp2.lines),
                        similarity: 1.0, // Exact match
                    });
                }
            }
        }
    }

    // Also find near-duplicates using structure similarity
    for i in 0..fingerprints.len() {
        for j in (i + 1)..fingerprints.len() {
            let fp1 = &fingerprints[i];
            let fp2 = &fingerprints[j];

            // Skip if already found as exact duplicate
            if fp1.hash == fp2.hash {
                continue;
            }

            // Skip if same function
            if fp1.file == fp2.file && fp1.line == fp2.line {
                continue;
            }

            // Calculate similarity
            let similarity = calculate_similarity(&fp1.structure, &fp2.structure);

            // Report if similarity is high (>80%)
            if similarity >= 0.8 {
                duplicates.push(DuplicateBlock {
                    file1: fp1.file.clone(),
                    file2: fp2.file.clone(),
                    line1: fp1.line,
                    line2: fp2.line,
                    name1: fp1.name.clone(),
                    name2: fp2.name.clone(),
                    lines: fp1.lines.max(fp2.lines),
                    similarity,
                });
            }
        }
    }

    // Calculate totals
    let total_duplicated_lines: usize = duplicates.iter().map(|d| d.lines).sum();
    let total_lines: usize = fingerprints.iter().map(|f| f.lines).sum();
    let duplication_ratio = if total_lines > 0 {
        total_duplicated_lines as f32 / total_lines as f32
    } else {
        0.0
    };

    // Sort by similarity (highest first)
    duplicates.sort_by(|a, b| b.similarity.partial_cmp(&a.similarity).unwrap_or(std::cmp::Ordering::Equal));

    Ok(DuplicateReport {
        duplicates,
        total_duplicated_lines,
        duplication_ratio,
    })
}

/// Calculate similarity between two structure strings using Levenshtein distance
fn calculate_similarity(s1: &str, s2: &str) -> f32 {
    let lines1: Vec<&str> = s1.lines().collect();
    let lines2: Vec<&str> = s2.lines().collect();

    if lines1.is_empty() && lines2.is_empty() {
        return 1.0;
    }

    if lines1.is_empty() || lines2.is_empty() {
        return 0.0;
    }

    // Use longest common subsequence for similarity
    let lcs_len = longest_common_subsequence(&lines1, &lines2);
    let max_len = lines1.len().max(lines2.len());

    lcs_len as f32 / max_len as f32
}

fn longest_common_subsequence(a: &[&str], b: &[&str]) -> usize {
    let m = a.len();
    let n = b.len();

    let mut dp = vec![vec![0; n + 1]; m + 1];

    for i in 1..=m {
        for j in 1..=n {
            if a[i - 1] == b[j - 1] {
                dp[i][j] = dp[i - 1][j - 1] + 1;
            } else {
                dp[i][j] = dp[i - 1][j].max(dp[i][j - 1]);
            }
        }
    }

    dp[m][n]
}
