use codebase_analysis::graph::{is_asset_import, DependencyGraph, NodeType};
use std::path::PathBuf;

// ============================================================================
// Cycle Detection Tests
// ============================================================================

#[test]
fn test_no_cycles_in_acyclic_graph() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root.clone());

    // A -> B -> C (no cycle)
    graph.add_dependency(&root.join("src/a.ts"), &root.join("src/b.ts"));
    graph.add_dependency(&root.join("src/b.ts"), &root.join("src/c.ts"));

    let stats = graph.stats();
    assert_eq!(stats.cycle_count, 0, "Should have no cycles");

    let json = graph.to_graph_json();
    assert!(json.cycles.is_empty(), "Cycles should be empty");
    assert!(json.metadata.is_none(), "Metadata should be None when no cycles");
}

#[test]
fn test_simple_cycle_detection() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root.clone());

    // A -> B -> A (simple cycle)
    graph.add_dependency(&root.join("src/a.ts"), &root.join("src/b.ts"));
    graph.add_dependency(&root.join("src/b.ts"), &root.join("src/a.ts"));

    let stats = graph.stats();
    assert_eq!(stats.cycle_count, 1, "Should detect 1 cycle");

    let json = graph.to_graph_json();
    assert_eq!(json.cycles.len(), 1);
    assert_eq!(json.cycles[0].length, 2);
    assert!(json.metadata.is_some());
    assert!(json.metadata.as_ref().unwrap().has_cycles);
}

#[test]
fn test_three_node_cycle() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root.clone());

    // A -> B -> C -> A (3-node cycle)
    graph.add_dependency(&root.join("src/a.ts"), &root.join("src/b.ts"));
    graph.add_dependency(&root.join("src/b.ts"), &root.join("src/c.ts"));
    graph.add_dependency(&root.join("src/c.ts"), &root.join("src/a.ts"));

    let stats = graph.stats();
    assert_eq!(stats.cycle_count, 1, "Should detect 1 cycle");
    assert_eq!(stats.cycles[0].length, 3, "Cycle should have 3 files");
}

#[test]
fn test_cycle_excludes_external_deps() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root.clone());

    // A -> B -> A (cycle between files)
    // A -> react (external, not part of cycle)
    graph.add_dependency(&root.join("src/a.ts"), &root.join("src/b.ts"));
    graph.add_dependency(&root.join("src/b.ts"), &root.join("src/a.ts"));
    graph.add_external_dependency(&root.join("src/a.ts"), "react");

    let stats = graph.stats();
    assert_eq!(stats.cycle_count, 1);
    // Cycle should only contain the 2 files, not the external dep
    assert_eq!(stats.cycles[0].length, 2);
    assert!(!stats.cycles[0].files.contains(&"react".to_string()));
}

#[test]
fn test_multiple_cycles() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root.clone());

    // First cycle: A -> B -> A
    graph.add_dependency(&root.join("src/a.ts"), &root.join("src/b.ts"));
    graph.add_dependency(&root.join("src/b.ts"), &root.join("src/a.ts"));

    // Second cycle: X -> Y -> Z -> X
    graph.add_dependency(&root.join("src/x.ts"), &root.join("src/y.ts"));
    graph.add_dependency(&root.join("src/y.ts"), &root.join("src/z.ts"));
    graph.add_dependency(&root.join("src/z.ts"), &root.join("src/x.ts"));

    let stats = graph.stats();
    assert_eq!(stats.cycle_count, 2, "Should detect 2 separate cycles");

    // Cycles should be sorted by length (shorter first)
    assert_eq!(stats.cycles[0].length, 2);
    assert_eq!(stats.cycles[1].length, 3);
}

#[test]
fn test_cycle_in_json_output() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root.clone());

    graph.add_dependency(&root.join("src/index.ts"), &root.join("src/utils.ts"));
    graph.add_dependency(&root.join("src/utils.ts"), &root.join("src/index.ts"));

    let json_str = graph.to_json();

    assert!(json_str.contains("\"cycles\""), "JSON should contain cycles field");
    assert!(json_str.contains("\"metadata\""), "JSON should contain metadata");
    assert!(json_str.contains("\"has_cycles\": true"));
    assert!(json_str.contains("\"cycle_count\": 1"));
}

#[test]
fn test_add_file_node() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root.clone());

    graph.add_file(&root.join("src/index.ts"));

    let json = graph.to_graph_json();
    assert_eq!(json.nodes.len(), 1);
    assert_eq!(json.nodes[0].id, "src/index.ts");
    assert_eq!(json.nodes[0].node_type, NodeType::File);
}

#[test]
fn test_add_external_node() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root);

    graph.add_external("react");

    let json = graph.to_graph_json();
    assert_eq!(json.nodes.len(), 1);
    assert_eq!(json.nodes[0].id, "react");
    assert_eq!(json.nodes[0].node_type, NodeType::External);
}

#[test]
fn test_add_dependency() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root.clone());

    graph.add_dependency(
        &root.join("src/index.ts"),
        &root.join("src/utils.ts"),
    );

    let json = graph.to_graph_json();
    assert_eq!(json.nodes.len(), 2);
    assert_eq!(json.edges.len(), 1);
    assert_eq!(json.edges[0].from, "src/index.ts");
    assert_eq!(json.edges[0].to, "src/utils.ts");
    assert_eq!(json.edges[0].kind, "import");
}

#[test]
fn test_add_external_dependency() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root.clone());

    graph.add_external_dependency(&root.join("src/index.ts"), "react");

    let json = graph.to_graph_json();
    assert_eq!(json.nodes.len(), 2);
    assert_eq!(json.edges.len(), 1);
    assert_eq!(json.edges[0].from, "src/index.ts");
    assert_eq!(json.edges[0].to, "react");
}

#[test]
fn test_no_duplicate_nodes() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root.clone());

    // Add same file multiple times
    graph.add_file(&root.join("src/index.ts"));
    graph.add_file(&root.join("src/index.ts"));
    graph.add_file(&root.join("src/index.ts"));

    let json = graph.to_graph_json();
    assert_eq!(json.nodes.len(), 1);
}

#[test]
fn test_no_duplicate_edges() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root.clone());

    // Add same dependency multiple times
    graph.add_dependency(
        &root.join("src/index.ts"),
        &root.join("src/utils.ts"),
    );
    graph.add_dependency(
        &root.join("src/index.ts"),
        &root.join("src/utils.ts"),
    );

    let json = graph.to_graph_json();
    assert_eq!(json.edges.len(), 1);
}

#[test]
fn test_to_json_format() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root.clone());

    graph.add_dependency(
        &root.join("src/index.ts"),
        &root.join("src/utils.ts"),
    );
    graph.add_external_dependency(&root.join("src/index.ts"), "react");

    let json_str = graph.to_json();

    assert!(json_str.contains("\"nodes\""));
    assert!(json_str.contains("\"edges\""));
    assert!(json_str.contains("\"type\": \"file\""));
    assert!(json_str.contains("\"type\": \"external\""));
    assert!(json_str.contains("\"kind\": \"import\""));
}

#[test]
fn test_graph_stats() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root.clone());

    graph.add_file(&root.join("src/index.ts"));
    graph.add_file(&root.join("src/utils.ts"));
    graph.add_external("react");
    graph.add_external("lodash");
    graph.add_dependency(
        &root.join("src/index.ts"),
        &root.join("src/utils.ts"),
    );

    let stats = graph.stats();
    assert_eq!(stats.file_count, 2);
    assert_eq!(stats.asset_count, 0);
    assert_eq!(stats.external_count, 2);
    assert_eq!(stats.unresolved_count, 0);
    assert_eq!(stats.edge_count, 1);
}

#[test]
fn test_add_unresolved_dependency() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root.clone());

    graph.add_unresolved_dependency(&root.join("src/index.ts"), "./missing");

    let json = graph.to_graph_json();
    assert_eq!(json.nodes.len(), 2);
    assert_eq!(json.edges.len(), 1);

    let unresolved_node = json.nodes.iter().find(|n| n.id == "./missing").unwrap();
    assert_eq!(unresolved_node.node_type, NodeType::Unresolved);
}

#[test]
fn test_stats_with_unresolved() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root.clone());

    graph.add_file(&root.join("src/index.ts"));
    graph.add_external_dependency(&root.join("src/index.ts"), "react");
    graph.add_unresolved_dependency(&root.join("src/index.ts"), "./missing");

    let stats = graph.stats();
    assert_eq!(stats.file_count, 1);
    assert_eq!(stats.asset_count, 0);
    assert_eq!(stats.external_count, 1);
    assert_eq!(stats.unresolved_count, 1);
    assert_eq!(stats.edge_count, 2);
}

#[test]
fn test_add_asset_dependency() {
    let root = PathBuf::from("/project");
    let mut graph = DependencyGraph::new(root.clone());

    graph.add_asset_dependency(&root.join("src/index.ts"), "./styles.css");

    let json = graph.to_graph_json();
    assert_eq!(json.nodes.len(), 2);
    assert_eq!(json.edges.len(), 1);

    let asset_node = json.nodes.iter().find(|n| n.id == "./styles.css").unwrap();
    assert_eq!(asset_node.node_type, NodeType::Asset);

    let stats = graph.stats();
    assert_eq!(stats.asset_count, 1);
}

#[test]
fn test_is_asset_import_detection() {
    // CSS/SCSS
    assert!(is_asset_import("./styles.css"));
    assert!(is_asset_import("../components/Button.scss"));
    assert!(is_asset_import("./theme.sass"));

    // Images
    assert!(is_asset_import("./logo.svg"));
    assert!(is_asset_import("./banner.png"));
    assert!(is_asset_import("./photo.jpg"));

    // Fonts
    assert!(is_asset_import("./font.woff2"));

    // Not assets (source files)
    assert!(!is_asset_import("./utils"));
    assert!(!is_asset_import("./utils.ts"));
    assert!(!is_asset_import("./component.tsx"));
    assert!(!is_asset_import("react"));
}
