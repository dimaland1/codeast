use codebase_analysis::resolver::{is_external_import, resolve_import, resolve_rust_mod};
use std::fs;
use std::path::PathBuf;

fn setup_test_dir(name: &str) -> PathBuf {
    let test_dir = PathBuf::from(format!("test_resolver_{}", name));
    let _ = fs::remove_dir_all(&test_dir);
    fs::create_dir_all(test_dir.join("src/components")).unwrap();
    test_dir
}

fn cleanup_test_dir(test_dir: &PathBuf) {
    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_resolve_exact_path() {
    let test_dir = setup_test_dir("exact");

    // Create test file
    fs::write(test_dir.join("src/utils.ts"), "export {}").unwrap();

    let base_file = test_dir.join("src/index.ts");
    let result = resolve_import(&base_file, "./utils.ts");

    assert!(result.is_some());
    assert!(result.unwrap().ends_with("utils.ts"));

    cleanup_test_dir(&test_dir);
}

#[test]
fn test_resolve_with_extension() {
    let test_dir = setup_test_dir("ext");

    // Create test file without extension in import
    fs::write(test_dir.join("src/utils.ts"), "export {}").unwrap();

    let base_file = test_dir.join("src/index.ts");
    let result = resolve_import(&base_file, "./utils");

    assert!(result.is_some(), "Should resolve ./utils to utils.ts");
    assert!(result.unwrap().ends_with("utils.ts"));

    cleanup_test_dir(&test_dir);
}

#[test]
fn test_resolve_index_file() {
    let test_dir = setup_test_dir("index");

    // Create index file in subdirectory
    let index_file = test_dir.join("src/components/index.ts");
    fs::write(&index_file, "export {}").unwrap();

    let base_file = test_dir.join("src/index.ts");
    let result = resolve_import(&base_file, "./components");

    assert!(result.is_some(), "Should resolve ./components to components/index.ts");
    let resolved = result.unwrap();

    // Check the resolved path points to the index.ts file
    let resolved_canonical = resolved.canonicalize().unwrap_or(resolved);
    let expected_canonical = index_file.canonicalize().unwrap();
    assert_eq!(resolved_canonical, expected_canonical);

    cleanup_test_dir(&test_dir);
}

#[test]
fn test_resolve_parent_directory() {
    let test_dir = setup_test_dir("parent");

    // Create file in parent directory
    fs::write(test_dir.join("src/utils.ts"), "export {}").unwrap();

    let base_file = test_dir.join("src/components/Button.tsx");
    let result = resolve_import(&base_file, "../utils");

    assert!(result.is_some());
    assert!(result.unwrap().ends_with("utils.ts"));

    cleanup_test_dir(&test_dir);
}

#[test]
fn test_external_import_returns_none() {
    let base_file = PathBuf::from("/project/src/index.ts");
    let result = resolve_import(&base_file, "react");

    assert!(result.is_none());
}

#[test]
fn test_nonexistent_import_returns_none() {
    let test_dir = setup_test_dir("nonexistent");

    let base_file = test_dir.join("src/index.ts");
    let result = resolve_import(&base_file, "./nonexistent");

    assert!(result.is_none());

    cleanup_test_dir(&test_dir);
}

#[test]
fn test_is_external_import() {
    assert!(is_external_import("react"));
    assert!(is_external_import("@types/node"));
    assert!(is_external_import("lodash/merge"));

    assert!(!is_external_import("./utils"));
    assert!(!is_external_import("../lib/helper"));
    assert!(!is_external_import("/absolute/path"));
}

// ============================================================================
// Rust mod resolution tests
// ============================================================================

#[test]
fn test_resolve_rust_mod_to_file() {
    let test_dir = setup_test_dir("rust_mod_file");

    // Create a Rust project structure:
    // src/lib.rs (contains: mod utils;)
    // src/utils.rs
    fs::create_dir_all(test_dir.join("src")).unwrap();
    fs::write(test_dir.join("src/lib.rs"), "mod utils;").unwrap();
    fs::write(test_dir.join("src/utils.rs"), "pub fn helper() {}").unwrap();

    let lib_file = test_dir.join("src/lib.rs");
    let result = resolve_rust_mod(&lib_file, "utils");

    assert!(result.is_some(), "Should resolve mod utils to utils.rs");
    let resolved = result.unwrap();
    assert!(
        resolved.ends_with("utils.rs"),
        "Resolved path should end with utils.rs, got: {:?}",
        resolved
    );

    cleanup_test_dir(&test_dir);
}

#[test]
fn test_resolve_rust_mod_to_directory() {
    let test_dir = setup_test_dir("rust_mod_dir");

    // Create a Rust project structure:
    // src/lib.rs (contains: mod utils;)
    // src/utils/mod.rs
    fs::create_dir_all(test_dir.join("src/utils")).unwrap();
    fs::write(test_dir.join("src/lib.rs"), "mod utils;").unwrap();
    fs::write(test_dir.join("src/utils/mod.rs"), "pub fn helper() {}").unwrap();

    let lib_file = test_dir.join("src/lib.rs");
    let result = resolve_rust_mod(&lib_file, "utils");

    assert!(result.is_some(), "Should resolve mod utils to utils/mod.rs");
    let resolved = result.unwrap();
    assert!(
        resolved.to_string_lossy().contains("utils") && resolved.ends_with("mod.rs"),
        "Resolved path should be utils/mod.rs, got: {:?}",
        resolved
    );

    cleanup_test_dir(&test_dir);
}

#[test]
fn test_resolve_rust_mod_prefers_file_over_directory() {
    let test_dir = setup_test_dir("rust_mod_prefer");

    // Create both utils.rs AND utils/mod.rs - should prefer utils.rs
    fs::create_dir_all(test_dir.join("src/utils")).unwrap();
    fs::write(test_dir.join("src/lib.rs"), "mod utils;").unwrap();
    fs::write(test_dir.join("src/utils.rs"), "// file version").unwrap();
    fs::write(test_dir.join("src/utils/mod.rs"), "// dir version").unwrap();

    let lib_file = test_dir.join("src/lib.rs");
    let result = resolve_rust_mod(&lib_file, "utils");

    assert!(result.is_some());
    let resolved = result.unwrap();
    // Should resolve to utils.rs (file), not utils/mod.rs (directory)
    assert!(
        resolved.ends_with("utils.rs"),
        "Should prefer utils.rs over utils/mod.rs, got: {:?}",
        resolved
    );

    cleanup_test_dir(&test_dir);
}
