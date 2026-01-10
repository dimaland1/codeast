use codebase_analysis::symbols::{
    extract_js_symbols_with_calls_from_source, extract_rust_symbols_with_calls_from_source,
};

// Helper to find function by name
fn find_fn<'a>(
    symbols: &'a codebase_analysis::symbols::FileSymbols,
    name: &str,
) -> &'a codebase_analysis::symbols::FunctionSymbol {
    symbols
        .functions
        .iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| {
            panic!(
                "Function '{}' not found. Available: {:?}",
                name,
                symbols.functions.iter().map(|f| &f.name).collect::<Vec<_>>()
            )
        })
}

// ============================================================================
// JavaScript Call Extraction Tests
// ============================================================================

#[test]
fn test_js_simple_function_call() {
    let code = r#"
function helper() {
    return 42;
}

function main() {
    const result = helper();
    return result;
}
"#;
    let lang = tree_sitter_typescript::language_typescript();
    let symbols = extract_js_symbols_with_calls_from_source(code, lang).unwrap();

    let main_fn = find_fn(&symbols, "main");
    assert!(main_fn.calls.contains(&"helper".to_string()));
}

#[test]
fn test_js_multiple_calls() {
    let code = r#"
function processData(data) {
    validate(data);
    const transformed = transform(data);
    save(transformed);
    return transformed;
}
"#;
    let lang = tree_sitter_typescript::language_typescript();
    let symbols = extract_js_symbols_with_calls_from_source(code, lang).unwrap();

    let func = find_fn(&symbols, "processData");
    assert!(func.calls.contains(&"validate".to_string()));
    assert!(func.calls.contains(&"transform".to_string()));
    assert!(func.calls.contains(&"save".to_string()));
}

#[test]
fn test_js_method_calls() {
    let code = r#"
function example() {
    console.log("hello");
    arr.push(1);
    obj.method();
}
"#;
    let lang = tree_sitter_typescript::language_typescript();
    let symbols = extract_js_symbols_with_calls_from_source(code, lang).unwrap();

    let func = find_fn(&symbols, "example");
    assert!(func.calls.contains(&"console.log".to_string()));
    assert!(func.calls.contains(&"arr.push".to_string()));
    assert!(func.calls.contains(&"obj.method".to_string()));
}

#[test]
fn test_js_nested_calls() {
    let code = r#"
function outer() {
    const result = process(transform(getData()));
    return result;
}
"#;
    let lang = tree_sitter_typescript::language_typescript();
    let symbols = extract_js_symbols_with_calls_from_source(code, lang).unwrap();

    let func = find_fn(&symbols, "outer");
    assert!(func.calls.contains(&"process".to_string()));
    assert!(func.calls.contains(&"transform".to_string()));
    assert!(func.calls.contains(&"getData".to_string()));
}

#[test]
fn test_js_no_duplicate_calls() {
    let code = r#"
function repeated() {
    log("first");
    log("second");
    log("third");
}
"#;
    let lang = tree_sitter_typescript::language_typescript();
    let symbols = extract_js_symbols_with_calls_from_source(code, lang).unwrap();

    let func = find_fn(&symbols, "repeated");
    // Should only have one "log" entry, not three
    let log_count = func.calls.iter().filter(|c| *c == "log").count();
    assert_eq!(log_count, 1);
}

#[test]
fn test_js_callback_calls() {
    let code = r#"
function withCallback() {
    arr.map(x => transform(x));
    arr.filter(x => validate(x));
}
"#;
    let lang = tree_sitter_typescript::language_typescript();
    let symbols = extract_js_symbols_with_calls_from_source(code, lang).unwrap();

    let func = find_fn(&symbols, "withCallback");
    assert!(func.calls.contains(&"arr.map".to_string()));
    assert!(func.calls.contains(&"arr.filter".to_string()));
}

#[test]
fn test_js_no_calls() {
    let code = r#"
function pure(x, y) {
    return x + y;
}
"#;
    let lang = tree_sitter_typescript::language_typescript();
    let symbols = extract_js_symbols_with_calls_from_source(code, lang).unwrap();

    let func = find_fn(&symbols, "pure");
    assert!(func.calls.is_empty());
}

#[test]
fn test_js_conditional_calls() {
    let code = r#"
function conditional(flag) {
    if (flag) {
        doA();
    } else {
        doB();
    }
}
"#;
    let lang = tree_sitter_typescript::language_typescript();
    let symbols = extract_js_symbols_with_calls_from_source(code, lang).unwrap();

    let func = find_fn(&symbols, "conditional");
    assert!(func.calls.contains(&"doA".to_string()));
    assert!(func.calls.contains(&"doB".to_string()));
}

// ============================================================================
// TypeScript Call Extraction Tests
// ============================================================================

#[test]
fn test_ts_typed_calls() {
    let code = r#"
function processUser(user: User): Result {
    const validated = validateUser(user);
    const saved = saveToDatabase(validated);
    return createResult(saved);
}
"#;
    let lang = tree_sitter_typescript::language_typescript();
    let symbols = extract_js_symbols_with_calls_from_source(code, lang).unwrap();

    let func = find_fn(&symbols, "processUser");
    assert!(func.calls.contains(&"validateUser".to_string()));
    assert!(func.calls.contains(&"saveToDatabase".to_string()));
    assert!(func.calls.contains(&"createResult".to_string()));
}

// ============================================================================
// Rust Call Extraction Tests
// ============================================================================

#[test]
fn test_rust_simple_function_call() {
    let code = r#"
fn helper() -> i32 {
    42
}

fn main() {
    let result = helper();
    println!("{}", result);
}
"#;
    let symbols = extract_rust_symbols_with_calls_from_source(code).unwrap();

    let main_fn = find_fn(&symbols, "main");
    assert!(main_fn.calls.contains(&"helper".to_string()));
    assert!(main_fn.calls.contains(&"println!".to_string()));
}

#[test]
fn test_rust_method_calls() {
    let code = r#"
fn process_vec(v: Vec<i32>) {
    v.push(1);
    v.pop();
    v.len();
}
"#;
    let symbols = extract_rust_symbols_with_calls_from_source(code).unwrap();

    let func = find_fn(&symbols, "process_vec");
    assert!(func.calls.contains(&"push".to_string()));
    assert!(func.calls.contains(&"pop".to_string()));
    assert!(func.calls.contains(&"len".to_string()));
}

#[test]
fn test_rust_scoped_calls() {
    let code = r#"
fn create_file() {
    let file = std::fs::File::create("test.txt");
    let path = std::path::Path::new("dir");
}
"#;
    let symbols = extract_rust_symbols_with_calls_from_source(code).unwrap();

    let func = find_fn(&symbols, "create_file");
    // Should capture the full scoped path
    assert!(!func.calls.is_empty());
}

#[test]
fn test_rust_macro_calls() {
    let code = r#"
fn with_macros() {
    println!("hello");
    vec![1, 2, 3];
    format!("test {}", 42);
}
"#;
    let symbols = extract_rust_symbols_with_calls_from_source(code).unwrap();

    let func = find_fn(&symbols, "with_macros");
    assert!(func.calls.contains(&"println!".to_string()));
    assert!(func.calls.contains(&"vec!".to_string()));
    assert!(func.calls.contains(&"format!".to_string()));
}

#[test]
fn test_rust_no_calls() {
    let code = r#"
fn pure(x: i32, y: i32) -> i32 {
    x + y
}
"#;
    let symbols = extract_rust_symbols_with_calls_from_source(code).unwrap();

    let func = find_fn(&symbols, "pure");
    assert!(func.calls.is_empty());
}

#[test]
fn test_rust_multiple_functions_calls() {
    let code = r#"
fn a() {
    b();
}

fn b() {
    c();
}

fn c() {
    println!("end");
}
"#;
    let symbols = extract_rust_symbols_with_calls_from_source(code).unwrap();

    let a_fn = find_fn(&symbols, "a");
    assert!(a_fn.calls.contains(&"b".to_string()));

    let b_fn = find_fn(&symbols, "b");
    assert!(b_fn.calls.contains(&"c".to_string()));

    let c_fn = find_fn(&symbols, "c");
    assert!(c_fn.calls.contains(&"println!".to_string()));
}

#[test]
fn test_rust_chained_method_calls() {
    let code = r#"
fn chain() {
    let result = vec.iter().map(|x| x + 1).collect();
}
"#;
    let symbols = extract_rust_symbols_with_calls_from_source(code).unwrap();

    let func = find_fn(&symbols, "chain");
    // Should capture iter, map, collect
    assert!(func.calls.contains(&"iter".to_string()));
    assert!(func.calls.contains(&"map".to_string()));
    assert!(func.calls.contains(&"collect".to_string()));
}

#[test]
fn test_rust_conditional_calls() {
    let code = r#"
fn conditional(flag: bool) {
    if flag {
        do_a();
    } else {
        do_b();
    }
}
"#;
    let symbols = extract_rust_symbols_with_calls_from_source(code).unwrap();

    let func = find_fn(&symbols, "conditional");
    assert!(func.calls.contains(&"do_a".to_string()));
    assert!(func.calls.contains(&"do_b".to_string()));
}

// ============================================================================
// Edge Cases
// ============================================================================

#[test]
fn test_js_iife_calls() {
    let code = r#"
function withIIFE() {
    (function() {
        innerCall();
    })();
}
"#;
    let lang = tree_sitter_typescript::language_typescript();
    let symbols = extract_js_symbols_with_calls_from_source(code, lang).unwrap();

    let func = find_fn(&symbols, "withIIFE");
    // The IIFE itself is a call, and innerCall should be detected
    assert!(!func.calls.is_empty());
}

#[test]
fn test_rust_closure_calls() {
    let code = r#"
fn with_closure() {
    let f = |x| transform(x);
    f(42);
}
"#;
    let symbols = extract_rust_symbols_with_calls_from_source(code).unwrap();

    let func = find_fn(&symbols, "with_closure");
    assert!(func.calls.contains(&"transform".to_string()));
    assert!(func.calls.contains(&"f".to_string()));
}
