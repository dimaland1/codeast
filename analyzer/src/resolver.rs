use std::path::{Path, PathBuf};

// ============================================================================
// JS/TS Resolution
// ============================================================================

/// Extensions to try when resolving JS/TS imports (in order)
const JS_EXTENSIONS: &[&str] = &[".ts", ".tsx", ".js", ".jsx"];

/// Index files to try when import points to a directory
const JS_INDEX_FILES: &[&str] = &["index.ts", "index.tsx", "index.js", "index.jsx"];

/// Astro extensions
const ASTRO_EXTENSIONS: &[&str] = &[".astro", ".ts", ".tsx", ".js", ".jsx"];

/// Resolve a JS/TS/Astro import source to an actual file path.
pub fn resolve_import(base_file: &Path, import_source: &str) -> Option<PathBuf> {
    // External imports don't get resolved
    if !import_source.starts_with('.') && !import_source.starts_with('/') {
        return None;
    }

    let base_dir = base_file.parent()?;

    // Normalize import source: strip leading "./" for cleaner path joining
    let normalized_source = import_source.strip_prefix("./").unwrap_or(import_source);

    // Construct the target path
    let target = base_dir.join(normalized_source);

    // Determine which extensions to try based on the base file
    let extensions = if base_file
        .extension()
        .map(|e| e == "astro")
        .unwrap_or(false)
    {
        ASTRO_EXTENSIONS
    } else {
        JS_EXTENSIONS
    };

    // Strategy 1: Exact match (e.g., ./utils.ts)
    if target.is_file() {
        return Some(normalize_path(&target));
    }

    // Strategy 2: Try adding extensions (e.g., ./utils -> ./utils.ts)
    for ext in extensions {
        let with_ext = PathBuf::from(format!("{}{}", target.display(), ext));
        if with_ext.is_file() {
            return Some(normalize_path(&with_ext));
        }
    }

    // Strategy 3: Try index files if target is a directory
    if target.is_dir() {
        for index_file in JS_INDEX_FILES {
            let index_path = target.join(index_file);
            if index_path.is_file() {
                return Some(normalize_path(&index_path));
            }
        }
    }

    // Also try index files even if directory check fails
    for index_file in JS_INDEX_FILES {
        let index_path = target.join(index_file);
        if index_path.is_file() {
            return Some(normalize_path(&index_path));
        }
    }

    None
}

// ============================================================================
// Rust Resolution
// ============================================================================

/// Resolve a Rust import (use statement) to an actual file path.
///
/// # Arguments
/// * `base_file` - The file containing the use statement
/// * `import_source` - The import source (e.g., "crate::utils", "super::helper")
/// * `crate_root` - The root of the crate (where Cargo.toml is, src/ directory)
pub fn resolve_rust_import(
    base_file: &Path,
    import_source: &str,
    crate_root: &Path,
) -> Option<PathBuf> {
    // Handle crate:: imports
    if let Some(path) = import_source.strip_prefix("crate::") {
        return resolve_rust_crate_path(path, crate_root);
    }

    // Handle super:: imports
    if import_source.starts_with("super::") {
        return resolve_rust_super_path(base_file, import_source);
    }

    // Handle self:: imports
    if let Some(path) = import_source.strip_prefix("self::") {
        let base_dir = base_file.parent()?;
        return resolve_rust_module_in_dir(base_dir, path);
    }

    // External crate - don't resolve
    None
}

/// Resolve a mod declaration (e.g., `mod utils;`) to its actual file path.
///
/// # Arguments
/// * `base_file` - The file containing the mod declaration
/// * `mod_name` - The module name (e.g., "utils")
pub fn resolve_rust_mod(base_file: &Path, mod_name: &str) -> Option<PathBuf> {
    resolve_rust_mod_declaration(base_file, mod_name)
}

/// Resolve a mod declaration to its file
fn resolve_rust_mod_declaration(base_file: &Path, mod_name: &str) -> Option<PathBuf> {
    let base_dir = base_file.parent()?;

    // Check if we're in a mod.rs or lib.rs/main.rs file
    let file_name = base_file.file_name()?.to_str()?;

    if file_name == "mod.rs" || file_name == "lib.rs" || file_name == "main.rs" {
        // Look for mod_name.rs or mod_name/mod.rs in the same directory
        let direct_file = base_dir.join(format!("{}.rs", mod_name));
        if direct_file.is_file() {
            return Some(normalize_path(&direct_file));
        }

        let mod_file = base_dir.join(mod_name).join("mod.rs");
        if mod_file.is_file() {
            return Some(normalize_path(&mod_file));
        }
    } else {
        // For a file like foo.rs, look in foo/mod_name.rs or foo/mod_name/mod.rs
        let file_stem = base_file.file_stem()?.to_str()?;
        let sibling_dir = base_dir.join(file_stem);

        let direct_file = sibling_dir.join(format!("{}.rs", mod_name));
        if direct_file.is_file() {
            return Some(normalize_path(&direct_file));
        }

        let mod_file = sibling_dir.join(mod_name).join("mod.rs");
        if mod_file.is_file() {
            return Some(normalize_path(&mod_file));
        }
    }

    None
}

/// Resolve a crate:: path
fn resolve_rust_crate_path(path: &str, crate_root: &Path) -> Option<PathBuf> {
    let src_dir = crate_root.join("src");

    // Get the first segment of the path
    let segments: Vec<&str> = path.split("::").collect();
    if segments.is_empty() {
        return None;
    }

    // Build the path
    resolve_rust_module_in_dir(&src_dir, segments[0])
}

/// Resolve a super:: path
fn resolve_rust_super_path(base_file: &Path, import_source: &str) -> Option<PathBuf> {
    let mut current_dir = base_file.parent()?;
    let file_name = base_file.file_name()?.to_str()?;
    let mut remaining = import_source;

    // For regular files like helper.rs, super:: refers to the containing module (same directory)
    // For mod.rs/lib.rs/main.rs, super:: refers to the parent module (parent directory)
    let is_module_root = matches!(file_name, "mod.rs" | "lib.rs" | "main.rs");

    // Count and consume super:: prefixes
    while let Some(rest) = remaining.strip_prefix("super::") {
        if is_module_root {
            // For mod.rs, each super:: goes up one directory
            current_dir = current_dir.parent()?;
        }
        // For non-module-root files, the first super:: stays in the same directory
        // (the parent module is represented by this directory)
        // Additional super:: would go up, but we only track after the first one
        remaining = rest;

        // After first super::, subsequent ones always go up
        if !is_module_root {
            // After handling first super::, treat remaining as if we're in the directory
            // Any additional super:: will go up
            while let Some(rest2) = remaining.strip_prefix("super::") {
                current_dir = current_dir.parent()?;
                remaining = rest2;
            }
            break;
        }
    }

    // Get the first segment
    let segments: Vec<&str> = remaining.split("::").collect();
    if segments.is_empty() {
        return None;
    }

    resolve_rust_module_in_dir(current_dir, segments[0])
}

/// Resolve a module name in a directory
fn resolve_rust_module_in_dir(dir: &Path, module_name: &str) -> Option<PathBuf> {
    // Try module_name.rs
    let direct_file = dir.join(format!("{}.rs", module_name));
    if direct_file.is_file() {
        return Some(normalize_path(&direct_file));
    }

    // Try module_name/mod.rs
    let mod_file = dir.join(module_name).join("mod.rs");
    if mod_file.is_file() {
        return Some(normalize_path(&mod_file));
    }

    None
}

// ============================================================================
// Python Resolution
// ============================================================================

/// Python extensions to try
const PYTHON_EXTENSIONS: &[&str] = &[".py", ".pyi"];

/// Resolve a Python import to an actual file path.
///
/// # Arguments
/// * `base_file` - The file containing the import
/// * `import_source` - The import source (e.g., "os", ".utils", "..models")
/// * `project_root` - Optional project root directory
pub fn resolve_python_import(
    base_file: &Path,
    import_source: &str,
    project_root: Option<&Path>,
) -> Option<PathBuf> {
    let base_dir = base_file.parent()?;

    // Handle relative imports (starting with dots)
    if import_source.starts_with('.') {
        return resolve_python_relative_import(base_dir, import_source);
    }

    // For absolute imports, try to find in project structure
    if let Some(root) = project_root {
        if let Some(path) = resolve_python_absolute_import(root, import_source) {
            return Some(path);
        }
    }

    // Try to find in same directory or subdirectories
    resolve_python_absolute_import(base_dir, import_source)
}

/// Resolve a relative Python import (e.g., ".utils", "..models.user")
fn resolve_python_relative_import(base_dir: &Path, import_source: &str) -> Option<PathBuf> {
    let mut current_dir = base_dir.to_path_buf();

    // Count dots and move up directories
    let mut chars = import_source.chars().peekable();
    let mut dot_count = 0;

    while chars.peek() == Some(&'.') {
        chars.next();
        dot_count += 1;
    }

    // First dot = current directory, additional dots = go up
    for _ in 1..dot_count {
        current_dir = current_dir.parent()?.to_path_buf();
    }

    // Get the remaining module path
    let module_path: String = chars.collect();

    if module_path.is_empty() {
        // Just dots, referring to the package itself
        // Try __init__.py
        let init_path = current_dir.join("__init__.py");
        if init_path.is_file() {
            return Some(normalize_path(&init_path));
        }
        return None;
    }

    resolve_python_module_path(&current_dir, &module_path)
}

/// Resolve an absolute Python import
fn resolve_python_absolute_import(root: &Path, import_source: &str) -> Option<PathBuf> {
    resolve_python_module_path(root, import_source)
}

/// Resolve a dotted module path (e.g., "utils.helpers" -> utils/helpers.py)
fn resolve_python_module_path(base_dir: &Path, module_path: &str) -> Option<PathBuf> {
    // Split by dots and navigate
    let parts: Vec<&str> = module_path.split('.').collect();

    if parts.is_empty() {
        return None;
    }

    let mut current_path = base_dir.to_path_buf();

    // Navigate through all but the last part as directories
    for part in &parts[..parts.len() - 1] {
        current_path = current_path.join(part);
    }

    let last_part = parts[parts.len() - 1];

    // Try as a module file: module.py
    for ext in PYTHON_EXTENSIONS {
        let file_path = current_path.join(format!("{}{}", last_part, ext));
        if file_path.is_file() {
            return Some(normalize_path(&file_path));
        }
    }

    // Try as a package: module/__init__.py
    let package_init = current_path.join(last_part).join("__init__.py");
    if package_init.is_file() {
        return Some(normalize_path(&package_init));
    }

    None
}

/// Check if a Python import is external (standard library or third-party)
pub fn is_python_external_import(import_source: &str) -> bool {
    // Relative imports are never external
    if import_source.starts_with('.') {
        return false;
    }

    // This is a simplified check - in practice, you'd want to check against
    // known standard library modules and installed packages
    true
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Normalize a path to use forward slashes and resolve . and ..
fn normalize_path(path: &Path) -> PathBuf {
    match path.canonicalize() {
        Ok(p) => p,
        Err(_) => path.to_path_buf(),
    }
}

/// Check if a JS/TS import source is external (not a relative path)
pub fn is_external_import(import_source: &str) -> bool {
    !import_source.starts_with('.') && !import_source.starts_with('/')
}

/// Check if a Rust import is external (not crate/super/self)
pub fn is_rust_external_import(import_source: &str) -> bool {
    !import_source.starts_with("crate::")
        && !import_source.starts_with("super::")
        && !import_source.starts_with("self::")
}

/// Find the crate root (directory containing Cargo.toml) from a Rust file
pub fn find_crate_root(file_path: &Path) -> Option<PathBuf> {
    let mut current = file_path.parent();

    while let Some(dir) = current {
        if dir.join("Cargo.toml").is_file() {
            return Some(dir.to_path_buf());
        }
        current = dir.parent();
    }

    None
}
