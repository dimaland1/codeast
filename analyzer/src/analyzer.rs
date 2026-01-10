use anyhow::{Context, Result};
use crate::{
    complexity,
    duplicates,
    graph::{is_asset_import, DependencyGraph, GraphJson},
    parser::{self, ImportKind},
    resolver,
    symbols,
};
use ignore::WalkBuilder;
use std::path::{Path, PathBuf};

/// Configuration for running analysis
#[derive(Debug, Clone)]
pub struct AnalyzeConfig {
    pub root_path: PathBuf,
    pub extract_symbols: bool,
    pub detect_cycles: bool,
    pub extract_metrics: bool,
    pub extract_calls: bool,
    pub detect_duplicates: bool,
}

impl AnalyzeConfig {
    pub fn new(root_path: PathBuf) -> Self {
        Self {
            root_path,
            extract_symbols: false,
            detect_cycles: true,
            extract_metrics: false,
            extract_calls: false,
            detect_duplicates: false,
        }
    }

    pub fn with_symbols(mut self, extract: bool) -> Self {
        self.extract_symbols = extract;
        self
    }

    pub fn with_cycles(mut self, detect: bool) -> Self {
        self.detect_cycles = detect;
        self
    }

    pub fn with_metrics(mut self, extract: bool) -> Self {
        self.extract_metrics = extract;
        self
    }

    pub fn with_calls(mut self, extract: bool) -> Self {
        self.extract_calls = extract;
        self
    }

    pub fn with_duplicates(mut self, detect: bool) -> Self {
        self.detect_duplicates = detect;
        self
    }
}

/// Result of running analysis
#[derive(Debug)]
pub struct AnalysisResult {
    pub graph_json: GraphJson,
    pub json_string: String,
    pub file_count: usize,
    pub edge_count: usize,
    pub external_count: usize,
    pub asset_count: usize,
    pub unresolved_count: usize,
    pub cycle_count: usize,
}

/// Run analysis on a directory
pub fn analyze(config: AnalyzeConfig) -> Result<AnalysisResult> {
    let root_path = config.root_path.canonicalize()
        .with_context(|| format!("Failed to canonicalize path: {}", config.root_path.display()))?;

    if !root_path.exists() {
        anyhow::bail!("Path does not exist: {}", root_path.display());
    }

    if !root_path.is_dir() {
        anyhow::bail!("Path is not a directory: {}", root_path.display());
    }

    // Collect source files
    let files = collect_source_files(&root_path)?;

    // Build dependency graph
    let mut graph = DependencyGraph::new(root_path.clone());

    for file in &files {
        let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("");

        // Add file to graph
        graph.add_file(file);

        // Extract and process imports based on file type
        match parser::extract_imports(file) {
            Ok(imports) => {
                for import in imports {
                    process_import(&mut graph, file, &import, &root_path, ext);
                }
            }
            Err(e) => {
                eprintln!("Warning: Failed to parse {}: {}", file.display(), e);
            }
        }

        // Extract symbols if configured
        if config.extract_symbols || config.extract_calls {
            let symbols_result = if config.extract_calls {
                symbols::extract_symbols_with_calls(file)
            } else {
                symbols::extract_symbols(file)
            };

            match symbols_result {
                Ok(mut file_symbols) => {
                    // Add complexity metrics if configured
                    if config.extract_metrics {
                        match complexity::calculate_complexity(file) {
                            Ok(file_complexity) => {
                                // Merge complexity into symbols
                                for func in &mut file_symbols.functions {
                                    if let Some(fc) = file_complexity.functions.iter().find(|fc| fc.name == func.name) {
                                        func.complexity = Some(fc.metrics.clone());
                                    }
                                }
                            }
                            Err(e) => {
                                eprintln!("Warning: Failed to calculate complexity for {}: {}", file.display(), e);
                            }
                        }
                    }
                    graph.set_symbols(file, file_symbols);
                }
                Err(e) => {
                    eprintln!("Warning: Failed to extract symbols from {}: {}", file.display(), e);
                }
            }
        }
    }

    // Detect duplicates if configured
    let duplicate_report = if config.detect_duplicates {
        let file_refs: Vec<&Path> = files.iter().map(|p| p.as_path()).collect();
        match duplicates::find_duplicates_across_files(&file_refs) {
            Ok(report) => Some(report),
            Err(e) => {
                eprintln!("Warning: Failed to detect duplicates: {}", e);
                None
            }
        }
    } else {
        None
    };

    let stats = graph.stats();
    let mut graph_json = graph.to_graph_json();
    graph_json.duplicates = duplicate_report;

    let json_string = serde_json::to_string_pretty(&graph_json)
        .unwrap_or_else(|_| "{}".to_string());

    Ok(AnalysisResult {
        graph_json,
        json_string,
        file_count: stats.file_count,
        edge_count: stats.edge_count,
        external_count: stats.external_count,
        asset_count: stats.asset_count,
        unresolved_count: stats.unresolved_count,
        cycle_count: stats.cycle_count,
    })
}

fn process_import(
    graph: &mut DependencyGraph,
    file: &PathBuf,
    import: &parser::Import,
    root_path: &PathBuf,
    ext: &str,
) {
    match ext {
        "rs" => process_rust_import(graph, file, import, root_path),
        "js" | "jsx" | "ts" | "tsx" | "astro" => process_js_import(graph, file, import),
        "py" | "pyi" => process_python_import(graph, file, import, root_path),
        _ => {}
    }
}

fn process_rust_import(
    graph: &mut DependencyGraph,
    file: &PathBuf,
    import: &parser::Import,
    root_path: &PathBuf,
) {
    // Handle mod declarations separately - they're always internal
    if import.kind == ImportKind::ModDeclaration {
        match resolver::resolve_rust_mod(file, &import.source) {
            Some(resolved_path) => {
                graph.add_dependency(file, &resolved_path);
            }
            None => {
                graph.add_unresolved_dependency(file, &import.source);
            }
        }
        return;
    }

    // Handle use statements
    if import.is_external {
        graph.add_external_dependency(file, &import.source);
    } else {
        let crate_root = resolver::find_crate_root(file).unwrap_or_else(|| root_path.clone());

        match resolver::resolve_rust_import(file, &import.source, &crate_root) {
            Some(resolved_path) => {
                graph.add_dependency(file, &resolved_path);
            }
            None => {
                graph.add_unresolved_dependency(file, &import.source);
            }
        }
    }
}

fn process_js_import(graph: &mut DependencyGraph, file: &PathBuf, import: &parser::Import) {
    if import.is_external {
        graph.add_external_dependency(file, &import.source);
    } else if is_asset_import(&import.source) {
        graph.add_asset_dependency(file, &import.source);
    } else {
        match resolver::resolve_import(file, &import.source) {
            Some(resolved_path) => {
                graph.add_dependency(file, &resolved_path);
            }
            None => {
                graph.add_unresolved_dependency(file, &import.source);
            }
        }
    }
}

fn process_python_import(
    graph: &mut DependencyGraph,
    file: &PathBuf,
    import: &parser::Import,
    root_path: &PathBuf,
) {
    if import.is_external {
        graph.add_external_dependency(file, &import.source);
    } else {
        // Try to resolve internal Python import
        match resolver::resolve_python_import(file, &import.source, Some(root_path)) {
            Some(resolved_path) => {
                graph.add_dependency(file, &resolved_path);
            }
            None => {
                // Could not resolve - might be external or unresolved
                // Mark as external if it looks like a package name (no dots)
                if !import.source.starts_with('.') {
                    graph.add_external_dependency(file, &import.source);
                } else {
                    graph.add_unresolved_dependency(file, &import.source);
                }
            }
        }
    }
}

fn collect_source_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();

    let walker = WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .filter_entry(|entry| {
            let path = entry.path();

            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if matches!(
                    name,
                    "node_modules"
                        | "venv"
                        | ".venv"
                        | "target"
                        | ".git"
                        | "__pycache__"
                        | "dist"
                        | "build"
                ) {
                    return false;
                }
            }
            true
        })
        .build();

    for entry in walker {
        let entry = entry?;
        let path = entry.path();

        if path.is_file() {
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if matches!(ext, "ts" | "tsx" | "js" | "jsx" | "rs" | "astro" | "py" | "pyi") {
                    files.push(path.to_path_buf());
                }
            }
        }
    }

    files.sort();
    Ok(files)
}
