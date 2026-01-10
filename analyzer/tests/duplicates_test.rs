use codebase_analysis::duplicates::{
    find_duplicates_in_js_source, find_duplicates_in_rust_source,
};

// ============================================================================
// JavaScript/TypeScript Duplicate Detection Tests
// ============================================================================

#[test]
fn test_js_exact_duplicate_functions() {
    let code = r#"
function processA(data) {
    const result = validate(data);
    const transformed = transform(result);
    return save(transformed);
}

function processB(data) {
    const result = validate(data);
    const transformed = transform(result);
    return save(transformed);
}
"#;
    let lang = tree_sitter_typescript::language_typescript();
    let report = find_duplicates_in_js_source(code, lang).unwrap();

    assert!(!report.duplicates.is_empty(), "Should detect duplicate functions");
    assert_eq!(report.duplicates[0].similarity, 1.0, "Should be exact match");
}

#[test]
fn test_js_no_duplicates() {
    let code = r#"
function add(a, b) {
    return a + b;
}

function multiply(x, y) {
    const result = x * y;
    console.log(result);
    return result;
}
"#;
    let lang = tree_sitter_typescript::language_typescript();
    let report = find_duplicates_in_js_source(code, lang).unwrap();

    // Functions are different, should not be detected as duplicates
    let exact_duplicates: Vec<_> = report.duplicates.iter().filter(|d| d.similarity == 1.0).collect();
    assert!(exact_duplicates.is_empty(), "Should not detect unrelated functions as duplicates");
}

#[test]
fn test_js_similar_functions() {
    let code = r#"
function processUserA(user) {
    if (user.isValid) {
        const data = fetchUserData(user.id);
        const result = transformData(data);
        return saveData(result);
    }
    return null;
}

function processUserB(user) {
    if (user.isActive) {
        const info = fetchUserData(user.id);
        const output = transformData(info);
        return saveData(output);
    }
    return null;
}
"#;
    let lang = tree_sitter_typescript::language_typescript();
    let report = find_duplicates_in_js_source(code, lang).unwrap();

    // These functions have the same structure, different variable names
    // Should be detected as similar
    assert!(!report.duplicates.is_empty(), "Should detect similar functions");
}

#[test]
fn test_js_small_functions_ignored() {
    let code = r#"
function a() { return 1; }
function b() { return 1; }
"#;
    let lang = tree_sitter_typescript::language_typescript();
    let report = find_duplicates_in_js_source(code, lang).unwrap();

    // Small functions (< 3 lines) should be ignored
    assert!(report.duplicates.is_empty(), "Small functions should be ignored");
}

#[test]
fn test_js_different_structure_not_duplicate() {
    let code = r#"
function withLoop(items) {
    let sum = 0;
    for (const item of items) {
        sum += item;
    }
    return sum;
}

function withRecursion(items) {
    if (items.length === 0) {
        return 0;
    }
    return items[0] + withRecursion(items.slice(1));
}
"#;
    let lang = tree_sitter_typescript::language_typescript();
    let report = find_duplicates_in_js_source(code, lang).unwrap();

    // Different control flow structures should not be duplicates
    let high_similarity: Vec<_> = report.duplicates.iter().filter(|d| d.similarity >= 0.8).collect();
    assert!(high_similarity.is_empty(), "Different structures should not be similar");
}

// ============================================================================
// Rust Duplicate Detection Tests
// ============================================================================

#[test]
fn test_rust_exact_duplicate_functions() {
    let code = r#"
fn process_a(data: &str) -> String {
    let validated = validate(data);
    let transformed = transform(&validated);
    save(&transformed)
}

fn process_b(data: &str) -> String {
    let validated = validate(data);
    let transformed = transform(&validated);
    save(&transformed)
}
"#;
    let report = find_duplicates_in_rust_source(code).unwrap();

    assert!(!report.duplicates.is_empty(), "Should detect duplicate functions");
    assert_eq!(report.duplicates[0].similarity, 1.0, "Should be exact match");
}

#[test]
fn test_rust_no_duplicates() {
    let code = r#"
fn add(a: i32, b: i32) -> i32 {
    a + b
}

fn process(items: Vec<i32>) -> Vec<i32> {
    items.iter()
        .filter(|x| **x > 0)
        .map(|x| x * 2)
        .collect()
}
"#;
    let report = find_duplicates_in_rust_source(code).unwrap();

    let exact_duplicates: Vec<_> = report.duplicates.iter().filter(|d| d.similarity == 1.0).collect();
    assert!(exact_duplicates.is_empty(), "Should not detect unrelated functions as duplicates");
}

#[test]
fn test_rust_similar_functions() {
    let code = r#"
fn handle_user_a(user: &User) -> Result<Data, Error> {
    if user.is_valid {
        let data = fetch_user_data(&user.id);
        let result = transform_data(&data);
        save_data(&result)
    } else {
        Err(Error::Invalid)
    }
}

fn handle_user_b(account: &User) -> Result<Data, Error> {
    if account.is_valid {
        let info = fetch_user_data(&account.id);
        let output = transform_data(&info);
        save_data(&output)
    } else {
        Err(Error::Invalid)
    }
}
"#;
    let report = find_duplicates_in_rust_source(code).unwrap();

    assert!(!report.duplicates.is_empty(), "Should detect similar functions");
}

#[test]
fn test_rust_small_functions_ignored() {
    let code = r#"
fn a() -> i32 { 1 }
fn b() -> i32 { 1 }
"#;
    let report = find_duplicates_in_rust_source(code).unwrap();

    assert!(report.duplicates.is_empty(), "Small functions should be ignored");
}

#[test]
fn test_rust_match_vs_if_not_duplicate() {
    let code = r#"
fn with_match(x: Option<i32>) -> i32 {
    match x {
        Some(val) => val * 2,
        None => 0,
    }
}

fn with_if(x: Option<i32>) -> i32 {
    if let Some(val) = x {
        val * 2
    } else {
        0
    }
}
"#;
    let report = find_duplicates_in_rust_source(code).unwrap();

    // Different patterns (match vs if let) should not be exact duplicates
    let exact_duplicates: Vec<_> = report.duplicates.iter().filter(|d| d.similarity == 1.0).collect();
    assert!(exact_duplicates.is_empty(), "Different patterns should not be exact duplicates");
}

// ============================================================================
// Report Statistics Tests
// ============================================================================

#[test]
fn test_duplication_ratio() {
    let code = r#"
fn func_a() -> i32 {
    let x = 1;
    let y = 2;
    let z = 3;
    x + y + z
}

fn func_b() -> i32 {
    let x = 1;
    let y = 2;
    let z = 3;
    x + y + z
}

fn unique_func() -> String {
    let message = "hello";
    let formatted = format!("{} world", message);
    println!("{}", formatted);
    formatted
}
"#;
    let report = find_duplicates_in_rust_source(code).unwrap();

    // Should have some duplicates and a non-zero ratio
    assert!(!report.duplicates.is_empty());
    assert!(report.total_duplicated_lines > 0);
}

#[test]
fn test_duplicate_names_in_report() {
    let code = r#"
fn duplicated_func() -> i32 {
    let a = compute();
    let b = process(a);
    let c = finalize(b);
    c
}

fn another_duplicate() -> i32 {
    let a = compute();
    let b = process(a);
    let c = finalize(b);
    c
}
"#;
    let report = find_duplicates_in_rust_source(code).unwrap();

    if !report.duplicates.is_empty() {
        let dup = &report.duplicates[0];
        assert!(!dup.name1.is_empty());
        assert!(!dup.name2.is_empty());
        assert!(dup.lines > 0);
    }
}
