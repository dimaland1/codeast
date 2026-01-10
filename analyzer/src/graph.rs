use crate::duplicates::DuplicateReport;
use crate::symbols::FileSymbols;
use petgraph::algo::kosaraju_scc;
use petgraph::graph::{DiGraph, NodeIndex};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Asset file extensions
const ASSET_EXTENSIONS: &[&str] = &[
    "css", "scss", "sass", "less", "styl",
    "svg", "png", "jpg", "jpeg", "gif", "webp", "ico", "bmp",
    "woff", "woff2", "ttf", "eot", "otf",
    "mp3", "wav", "ogg", "mp4", "webm",
    "json", "yaml", "yml", "toml",
    "html", "htm", "xml",
];

/// Check if an import source is an asset based on extension
pub fn is_asset_import(import_source: &str) -> bool {
    import_source
        .rsplit('.')
        .next()
        .map(|ext| ASSET_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
        .unwrap_or(false)
}

/// Type of node in the dependency graph
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeType {
    File,
    External,
    Asset,
    Unresolved,
}

/// A node in the dependency graph
#[derive(Debug, Clone, Serialize)]
pub struct Node {
    pub id: String,
    #[serde(rename = "type")]
    pub node_type: NodeType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbols: Option<FileSymbols>,
}

/// An edge in the dependency graph
#[derive(Debug, Clone, Serialize)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub kind: String,
}

/// A cycle in the dependency graph
#[derive(Debug, Clone, Serialize)]
pub struct Cycle {
    pub files: Vec<String>,
    pub length: usize,
}

/// Metadata about the graph analysis
#[derive(Debug, Clone, Serialize)]
pub struct Metadata {
    pub has_cycles: bool,
    pub cycle_count: usize,
}

/// JSON output structure
#[derive(Debug, Serialize)]
pub struct GraphJson {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cycles: Vec<Cycle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Metadata>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duplicates: Option<DuplicateReport>,
}

/// Dependency graph for tracking import relationships
pub struct DependencyGraph {
    graph: DiGraph<Node, String>,
    node_indices: HashMap<String, NodeIndex>,
    root_path: PathBuf,
}

impl DependencyGraph {
    /// Create a new dependency graph
    pub fn new(root_path: PathBuf) -> Self {
        Self {
            graph: DiGraph::new(),
            node_indices: HashMap::new(),
            root_path,
        }
    }

    /// Add a file node to the graph
    pub fn add_file(&mut self, path: &Path) -> NodeIndex {
        let id = self.make_relative_id(path);
        self.add_node(id, NodeType::File)
    }

    /// Add an external dependency node to the graph
    pub fn add_external(&mut self, name: &str) -> NodeIndex {
        self.add_node(name.to_string(), NodeType::External)
    }

    /// Add a dependency edge between two file nodes
    pub fn add_dependency(&mut self, from: &Path, to: &Path) {
        let from_id = self.make_relative_id(from);
        let to_id = self.make_relative_id(to);

        let from_idx = self.add_node(from_id, NodeType::File);
        let to_idx = self.add_node(to_id, NodeType::File);

        if !self.graph.contains_edge(from_idx, to_idx) {
            self.graph.add_edge(from_idx, to_idx, "import".to_string());
        }
    }

    /// Add a dependency to an external package
    pub fn add_external_dependency(&mut self, from: &Path, external_name: &str) {
        let from_id = self.make_relative_id(from);

        let from_idx = self.add_node(from_id, NodeType::File);
        let to_idx = self.add_node(external_name.to_string(), NodeType::External);

        if !self.graph.contains_edge(from_idx, to_idx) {
            self.graph.add_edge(from_idx, to_idx, "import".to_string());
        }
    }

    /// Add a dependency to an unresolved import
    pub fn add_unresolved_dependency(&mut self, from: &Path, import_source: &str) {
        let from_id = self.make_relative_id(from);

        let from_idx = self.add_node(from_id, NodeType::File);
        let to_idx = self.add_node(import_source.to_string(), NodeType::Unresolved);

        if !self.graph.contains_edge(from_idx, to_idx) {
            self.graph.add_edge(from_idx, to_idx, "import".to_string());
        }
    }

    /// Add a dependency to an asset file (css, images, etc.)
    pub fn add_asset_dependency(&mut self, from: &Path, import_source: &str) {
        let from_id = self.make_relative_id(from);

        let from_idx = self.add_node(from_id, NodeType::File);
        let to_idx = self.add_node(import_source.to_string(), NodeType::Asset);

        if !self.graph.contains_edge(from_idx, to_idx) {
            self.graph.add_edge(from_idx, to_idx, "import".to_string());
        }
    }

    /// Convert the graph to JSON string
    pub fn to_json(&self) -> String {
        let graph_json = self.to_graph_json();
        serde_json::to_string_pretty(&graph_json).unwrap_or_else(|_| "{}".to_string())
    }

    /// Convert to the JSON structure
    pub fn to_graph_json(&self) -> GraphJson {
        let mut nodes: Vec<Node> = self
            .graph
            .node_weights()
            .cloned()
            .collect();

        // Sort nodes: files first, then assets, externals, unresolved; alphabetically within each group
        nodes.sort_by(|a, b| {
            let type_order = |t: &NodeType| match t {
                NodeType::File => 0,
                NodeType::Asset => 1,
                NodeType::External => 2,
                NodeType::Unresolved => 3,
            };
            match type_order(&a.node_type).cmp(&type_order(&b.node_type)) {
                std::cmp::Ordering::Equal => a.id.cmp(&b.id),
                other => other,
            }
        });

        let edges: Vec<Edge> = self
            .graph
            .edge_indices()
            .filter_map(|e| {
                let (source, target) = self.graph.edge_endpoints(e)?;
                let from_node = self.graph.node_weight(source)?;
                let to_node = self.graph.node_weight(target)?;
                let kind = self.graph.edge_weight(e)?;

                Some(Edge {
                    from: from_node.id.clone(),
                    to: to_node.id.clone(),
                    kind: kind.clone(),
                })
            })
            .collect();

        let cycles = self.detect_cycles();
        let metadata = if !cycles.is_empty() {
            Some(Metadata {
                has_cycles: true,
                cycle_count: cycles.len(),
            })
        } else {
            None
        };

        GraphJson {
            nodes,
            edges,
            cycles,
            metadata,
            duplicates: None,
        }
    }

    /// Detect cycles in the dependency graph using Kosaraju's algorithm
    /// Returns only cycles between file nodes (not external/asset/unresolved)
    pub fn detect_cycles(&self) -> Vec<Cycle> {
        let sccs = kosaraju_scc(&self.graph);

        let mut cycles: Vec<Cycle> = sccs
            .into_iter()
            .filter_map(|scc| {
                // A strongly connected component with more than one node is a cycle
                if scc.len() <= 1 {
                    return None;
                }

                // Only include file nodes in cycles
                let files: Vec<String> = scc
                    .iter()
                    .filter_map(|&idx| {
                        let node = self.graph.node_weight(idx)?;
                        if node.node_type == NodeType::File {
                            Some(node.id.clone())
                        } else {
                            None
                        }
                    })
                    .collect();

                // Only report if there are at least 2 files in the cycle
                if files.len() >= 2 {
                    Some(Cycle {
                        length: files.len(),
                        files,
                    })
                } else {
                    None
                }
            })
            .collect();

        // Sort cycles by length (shortest first), then alphabetically by first file
        cycles.sort_by(|a, b| {
            match a.length.cmp(&b.length) {
                std::cmp::Ordering::Equal => {
                    a.files.first().cmp(&b.files.first())
                }
                other => other,
            }
        });

        cycles
    }

    /// Get statistics about the graph
    pub fn stats(&self) -> GraphStats {
        let file_count = self
            .graph
            .node_weights()
            .filter(|n| n.node_type == NodeType::File)
            .count();

        let asset_count = self
            .graph
            .node_weights()
            .filter(|n| n.node_type == NodeType::Asset)
            .count();

        let external_count = self
            .graph
            .node_weights()
            .filter(|n| n.node_type == NodeType::External)
            .count();

        let unresolved_count = self
            .graph
            .node_weights()
            .filter(|n| n.node_type == NodeType::Unresolved)
            .count();

        let cycles = self.detect_cycles();

        GraphStats {
            file_count,
            asset_count,
            external_count,
            unresolved_count,
            edge_count: self.graph.edge_count(),
            cycle_count: cycles.len(),
            cycles,
        }
    }

    // Private helper methods

    fn add_node(&mut self, id: String, node_type: NodeType) -> NodeIndex {
        if let Some(&idx) = self.node_indices.get(&id) {
            return idx;
        }

        let node = Node {
            id: id.clone(),
            node_type,
            symbols: None,
        };
        let idx = self.graph.add_node(node);
        self.node_indices.insert(id, idx);
        idx
    }

    /// Set symbols for a file node
    pub fn set_symbols(&mut self, path: &Path, symbols: FileSymbols) {
        let id = self.make_relative_id(path);
        if let Some(&idx) = self.node_indices.get(&id) {
            if let Some(node) = self.graph.node_weight_mut(idx) {
                if node.node_type == NodeType::File && !symbols.is_empty() {
                    node.symbols = Some(symbols);
                }
            }
        }
    }

    fn make_relative_id(&self, path: &Path) -> String {
        path.strip_prefix(&self.root_path)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    }
}

/// Statistics about the dependency graph
#[derive(Debug)]
pub struct GraphStats {
    pub file_count: usize,
    pub asset_count: usize,
    pub external_count: usize,
    pub unresolved_count: usize,
    pub edge_count: usize,
    pub cycle_count: usize,
    pub cycles: Vec<Cycle>,
}
