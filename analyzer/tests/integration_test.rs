use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn get_project_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn get_test_project_path() -> PathBuf {
    get_project_root().join("test_project")
}

fn run_analyzer(args: &[&str]) -> (String, String, bool) {
    let output = Command::new("cargo")
        .args(["run", "--"])
        .args(args)
        .current_dir(get_project_root())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let success = output.status.success();

    (stdout, stderr, success)
}

#[test]
fn test_analyze_test_project() {
    let test_project = get_test_project_path();
    let output_file = get_project_root().join("test_output_analyze.json");

    // Clean up any existing output
    let _ = fs::remove_file(&output_file);

    let (stdout, _stderr, success) = run_analyzer(&[
        "--path",
        test_project.to_str().unwrap(),
        "--output",
        output_file.to_str().unwrap(),
    ]);

    assert!(success, "Analyzer should succeed");
    assert!(stdout.contains("Scan complete."), "Should print completion message");
    assert!(stdout.contains("Files:"), "Should print file count");
    assert!(stdout.contains("Dependencies:"), "Should print dependency count");
    assert!(stdout.contains("External packages:"), "Should print external count");
    assert!(output_file.exists(), "Should create output file");

    // Clean up
    let _ = fs::remove_file(&output_file);
}

#[test]
fn test_output_json_structure() {
    let test_project = get_test_project_path();
    let output_file = get_project_root().join("test_output_structure.json");

    // Clean up any existing output
    let _ = fs::remove_file(&output_file);

    let (_stdout, _stderr, success) = run_analyzer(&[
        "--path",
        test_project.to_str().unwrap(),
        "--output",
        output_file.to_str().unwrap(),
    ]);

    assert!(success);

    let json_content = fs::read_to_string(&output_file)
        .expect("Should be able to read output file");

    // Parse JSON to validate structure
    let parsed: serde_json::Value = serde_json::from_str(&json_content)
        .expect("Output should be valid JSON");

    assert!(parsed.get("nodes").is_some(), "Should have nodes array");
    assert!(parsed.get("edges").is_some(), "Should have edges array");

    let nodes = parsed["nodes"].as_array().unwrap();
    let edges = parsed["edges"].as_array().unwrap();

    // Should have file nodes
    let file_nodes: Vec<_> = nodes
        .iter()
        .filter(|n| n["type"] == "file")
        .collect();
    assert!(!file_nodes.is_empty(), "Should have file nodes");

    // Should have external nodes
    let external_nodes: Vec<_> = nodes
        .iter()
        .filter(|n| n["type"] == "external")
        .collect();
    assert!(!external_nodes.is_empty(), "Should have external nodes");

    // Should have edges with correct structure
    for edge in edges {
        assert!(edge.get("from").is_some(), "Edge should have 'from'");
        assert!(edge.get("to").is_some(), "Edge should have 'to'");
        assert!(edge.get("kind").is_some(), "Edge should have 'kind'");
        assert_eq!(edge["kind"], "import", "Edge kind should be 'import'");
    }

    // Clean up
    let _ = fs::remove_file(&output_file);
}

#[test]
fn test_custom_output_path() {
    let test_project = get_test_project_path();
    let custom_output = get_project_root().join("test_output_custom.json");

    // Clean up any existing output
    let _ = fs::remove_file(&custom_output);

    let (stdout, _stderr, success) = run_analyzer(&[
        "--path",
        test_project.to_str().unwrap(),
        "--output",
        custom_output.to_str().unwrap(),
    ]);

    assert!(success, "Analyzer should succeed");
    assert!(custom_output.exists(), "Should create custom output file");
    assert!(
        stdout.contains("test_output_custom.json"),
        "Should mention custom output path in summary"
    );

    // Clean up
    let _ = fs::remove_file(&custom_output);
}

#[test]
fn test_node_modules_ignored() {
    let test_project = get_test_project_path();
    let output_file = get_project_root().join("test_output_nodemodules.json");

    // Clean up any existing output
    let _ = fs::remove_file(&output_file);

    let (_stdout, _stderr, success) = run_analyzer(&[
        "--path",
        test_project.to_str().unwrap(),
        "--output",
        output_file.to_str().unwrap(),
    ]);

    assert!(success);

    let json_content = fs::read_to_string(&output_file).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json_content).unwrap();

    let nodes = parsed["nodes"].as_array().unwrap();

    // No node should contain "node_modules" in its path
    for node in nodes {
        let id = node["id"].as_str().unwrap();
        assert!(
            !id.contains("node_modules"),
            "Node '{}' should not be from node_modules",
            id
        );
    }

    // Clean up
    let _ = fs::remove_file(&output_file);
}

#[test]
fn test_external_packages_detected() {
    let test_project = get_test_project_path();
    let output_file = get_project_root().join("test_output_external.json");

    // Clean up any existing output
    let _ = fs::remove_file(&output_file);

    let (_stdout, _stderr, success) = run_analyzer(&[
        "--path",
        test_project.to_str().unwrap(),
        "--output",
        output_file.to_str().unwrap(),
    ]);

    assert!(success);

    let json_content = fs::read_to_string(&output_file).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json_content).unwrap();

    let nodes = parsed["nodes"].as_array().unwrap();
    let external_ids: Vec<&str> = nodes
        .iter()
        .filter(|n| n["type"] == "external")
        .map(|n| n["id"].as_str().unwrap())
        .collect();

    // Check for expected external packages
    assert!(external_ids.contains(&"react"), "Should detect react");
    assert!(external_ids.contains(&"lodash"), "Should detect lodash");
    assert!(external_ids.contains(&"fs"), "Should detect fs");
    assert!(external_ids.contains(&"path"), "Should detect path");
    assert!(external_ids.contains(&"axios"), "Should detect axios");

    // Clean up
    let _ = fs::remove_file(&output_file);
}

#[test]
fn test_resolved_dependencies() {
    let test_project = get_test_project_path();
    let output_file = get_project_root().join("test_output_resolved.json");

    // Clean up any existing output
    let _ = fs::remove_file(&output_file);

    let (_stdout, _stderr, success) = run_analyzer(&[
        "--path",
        test_project.to_str().unwrap(),
        "--output",
        output_file.to_str().unwrap(),
    ]);

    assert!(success);

    let json_content = fs::read_to_string(&output_file).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json_content).unwrap();

    let edges = parsed["edges"].as_array().unwrap();

    // Find edge from index.ts to utils.js
    let index_to_utils = edges.iter().find(|e| {
        let from = e["from"].as_str().unwrap();
        let to = e["to"].as_str().unwrap();
        from.contains("index.ts") && to.contains("utils")
    });

    assert!(
        index_to_utils.is_some(),
        "Should have resolved dependency from index.ts to utils.js"
    );

    // Clean up
    let _ = fs::remove_file(&output_file);
}

#[test]
fn test_asset_imports_detected() {
    let test_project = get_test_project_path();
    let output_file = get_project_root().join("test_output_assets.json");

    // Clean up any existing output
    let _ = fs::remove_file(&output_file);

    let (_stdout, _stderr, success) = run_analyzer(&[
        "--path",
        test_project.to_str().unwrap(),
        "--output",
        output_file.to_str().unwrap(),
    ]);

    assert!(success);

    let json_content = fs::read_to_string(&output_file).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json_content).unwrap();

    let nodes = parsed["nodes"].as_array().unwrap();

    // Should have asset node for ./styles.css
    let asset_nodes: Vec<_> = nodes
        .iter()
        .filter(|n| n["type"] == "asset")
        .collect();

    assert!(!asset_nodes.is_empty(), "Should have asset nodes");

    let css_asset = asset_nodes.iter().find(|n| {
        n["id"].as_str().unwrap().contains("styles.css")
    });
    assert!(css_asset.is_some(), "Should detect ./styles.css as asset");

    // Clean up
    let _ = fs::remove_file(&output_file);
}

#[test]
fn test_invalid_path_error() {
    let (stdout, stderr, success) = run_analyzer(&[
        "--path",
        "/nonexistent/path/that/does/not/exist",
    ]);

    assert!(!success, "Should fail for invalid path");
    assert!(
        stderr.contains("does not exist") || stdout.contains("does not exist"),
        "Should report path does not exist"
    );
}
