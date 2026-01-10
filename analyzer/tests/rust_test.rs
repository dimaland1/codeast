use codebase_analysis::parser::{extract_rust_imports_from_source, ImportKind};

#[test]
fn test_rust_use_crate() {
    let code = r#"
use crate::utils::helper;
use crate::config::Config;
"#;
    let imports = extract_rust_imports_from_source(code).unwrap();

    assert!(imports.len() >= 2);

    let crate_imports: Vec<_> = imports
        .iter()
        .filter(|i| i.source.starts_with("crate::"))
        .collect();

    assert!(!crate_imports.is_empty(), "Should detect crate:: imports");
    assert!(!crate_imports[0].is_external, "crate:: imports should be internal");
}

#[test]
fn test_rust_use_super() {
    let code = r#"
use super::config::Config;
use super::helper;
"#;
    let imports = extract_rust_imports_from_source(code).unwrap();

    let super_imports: Vec<_> = imports
        .iter()
        .filter(|i| i.source.starts_with("super::"))
        .collect();

    assert!(!super_imports.is_empty(), "Should detect super:: imports");
    assert!(!super_imports[0].is_external, "super:: imports should be internal");
}

#[test]
fn test_rust_use_self() {
    let code = r#"
use self::utils;
use self::config::Config;
"#;
    let imports = extract_rust_imports_from_source(code).unwrap();

    let self_imports: Vec<_> = imports
        .iter()
        .filter(|i| i.source.starts_with("self::"))
        .collect();

    assert!(!self_imports.is_empty(), "Should detect self:: imports");
    assert!(!self_imports[0].is_external, "self:: imports should be internal");
}

#[test]
fn test_rust_external_crate() {
    let code = r#"
use serde::{Serialize, Deserialize};
use wasm_bindgen::prelude::*;
use tokio::runtime::Runtime;
"#;
    let imports = extract_rust_imports_from_source(code).unwrap();

    let external_imports: Vec<_> = imports
        .iter()
        .filter(|i| i.is_external)
        .collect();

    assert!(external_imports.len() >= 3, "Should detect external crates");

    let sources: Vec<&str> = external_imports.iter().map(|i| i.source.as_str()).collect();
    assert!(sources.iter().any(|s| s.starts_with("serde")), "Should detect serde");
    assert!(sources.iter().any(|s| s.starts_with("wasm_bindgen")), "Should detect wasm_bindgen");
}

#[test]
fn test_rust_mod_declaration() {
    let code = r#"
mod utils;
mod config;
pub mod helpers;
"#;
    let imports = extract_rust_imports_from_source(code).unwrap();

    let mod_decls: Vec<_> = imports
        .iter()
        .filter(|i| i.kind == ImportKind::ModDeclaration)
        .collect();

    assert_eq!(mod_decls.len(), 3, "Should detect 3 mod declarations");

    // Mod declarations should NOT have "mod::" prefix - just the module name
    let sources: Vec<&str> = mod_decls.iter().map(|i| i.source.as_str()).collect();
    assert!(sources.contains(&"utils"), "Should detect mod utils");
    assert!(sources.contains(&"config"), "Should detect mod config");
    assert!(sources.contains(&"helpers"), "Should detect mod helpers");

    // All mod declarations should be internal, NOT external
    for decl in &mod_decls {
        assert!(!decl.is_external, "mod declaration '{}' should be internal", decl.source);
    }
}

#[test]
fn test_rust_std_import() {
    let code = r#"
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
"#;
    let imports = extract_rust_imports_from_source(code).unwrap();

    let std_imports: Vec<_> = imports
        .iter()
        .filter(|i| i.source.starts_with("std::"))
        .collect();

    assert_eq!(std_imports.len(), 3, "Should detect 3 std imports");
    assert!(std_imports.iter().all(|i| i.is_external), "std imports should be external");
}

#[test]
fn test_rust_mixed_imports() {
    let code = r#"
mod utils;

use std::collections::HashMap;
use crate::utils::helper;
use super::config;
use serde::Serialize;
"#;
    let imports = extract_rust_imports_from_source(code).unwrap();

    // Count by type
    let mod_count = imports.iter().filter(|i| i.kind == ImportKind::ModDeclaration).count();
    let internal_count = imports.iter().filter(|i| !i.is_external && i.kind == ImportKind::Import).count();
    let external_count = imports.iter().filter(|i| i.is_external).count();

    assert_eq!(mod_count, 1, "Should have 1 mod declaration");
    assert!(internal_count >= 2, "Should have at least 2 internal imports");
    assert!(external_count >= 2, "Should have at least 2 external imports");
}
