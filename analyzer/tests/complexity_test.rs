use codebase_analysis::complexity::{
    calculate_js_complexity_from_source, calculate_rust_complexity_from_source,
};

// Helper to find function by name
fn find_fn<'a>(result: &'a codebase_analysis::complexity::FileComplexity, name: &str) -> &'a codebase_analysis::complexity::FunctionComplexity {
    result.functions.iter().find(|f| f.name == name).unwrap_or_else(|| {
        panic!("Function '{}' not found. Available: {:?}", name, result.functions.iter().map(|f| &f.name).collect::<Vec<_>>())
    })
}

// ============================================================================
// JavaScript/TypeScript Complexity Tests
// ============================================================================

#[test]
fn test_js_simple_function() {
    let code = r#"
function add(a, b) {
    return a + b;
}
"#;
    let lang = tree_sitter_javascript::language();
    let result = calculate_js_complexity_from_source(code, lang).unwrap();

    let func = find_fn(&result, "add");
    assert_eq!(func.metrics.cyclomatic, 1);
    assert_eq!(func.metrics.max_nesting, 0);
}

#[test]
fn test_js_if_statement() {
    let code = r#"
function check(x) {
    if (x > 0) {
        return "positive";
    }
    return "non-positive";
}
"#;
    let lang = tree_sitter_javascript::language();
    let result = calculate_js_complexity_from_source(code, lang).unwrap();

    let func = find_fn(&result, "check");
    // Base(1) + if(1) = 2
    assert_eq!(func.metrics.cyclomatic, 2);
    assert!(func.metrics.max_nesting >= 1);
}

#[test]
fn test_js_nested_if() {
    let code = r#"
function nested(x, y) {
    if (x > 0) {
        if (y > 0) {
            return "both positive";
        }
    }
    return "not both";
}
"#;
    let lang = tree_sitter_javascript::language();
    let result = calculate_js_complexity_from_source(code, lang).unwrap();

    let func = find_fn(&result, "nested");
    // Base(1) + if(1) + if(1) = 3
    assert_eq!(func.metrics.cyclomatic, 3);
    assert!(func.metrics.max_nesting >= 2);
}

#[test]
fn test_js_if_else_chain() {
    let code = r#"
function grade(score) {
    if (score >= 90) {
        return "A";
    } else if (score >= 80) {
        return "B";
    } else if (score >= 70) {
        return "C";
    } else {
        return "F";
    }
}
"#;
    let lang = tree_sitter_javascript::language();
    let result = calculate_js_complexity_from_source(code, lang).unwrap();

    let func = find_fn(&result, "grade");
    // Base(1) + if(1) + else(1) + if(1) + else(1) + if(1) + else(1) = 7
    assert!(func.metrics.cyclomatic >= 4);
}

#[test]
fn test_js_for_loop() {
    let code = r#"
function sum(arr) {
    let total = 0;
    for (let i = 0; i < arr.length; i++) {
        total += arr[i];
    }
    return total;
}
"#;
    let lang = tree_sitter_javascript::language();
    let result = calculate_js_complexity_from_source(code, lang).unwrap();

    let func = find_fn(&result, "sum");
    // Base(1) + for(1) = 2
    assert_eq!(func.metrics.cyclomatic, 2);
}

#[test]
fn test_js_while_loop() {
    let code = r#"
function countdown(n) {
    while (n > 0) {
        console.log(n);
        n--;
    }
}
"#;
    let lang = tree_sitter_javascript::language();
    let result = calculate_js_complexity_from_source(code, lang).unwrap();

    let func = find_fn(&result, "countdown");
    // Base(1) + while(1) = 2
    assert_eq!(func.metrics.cyclomatic, 2);
}

#[test]
fn test_js_logical_operators() {
    let code = r#"
function validate(x, y) {
    if (x > 0 && y > 0) {
        return true;
    }
    if (x < 0 || y < 0) {
        return false;
    }
    return null;
}
"#;
    let lang = tree_sitter_javascript::language();
    let result = calculate_js_complexity_from_source(code, lang).unwrap();

    let func = find_fn(&result, "validate");
    // Base(1) + if(1) + &&(1) + if(1) + ||(1) = 5
    assert!(func.metrics.cyclomatic >= 4);
}

#[test]
fn test_js_ternary_expression() {
    let code = r#"
function abs(x) {
    return x >= 0 ? x : -x;
}
"#;
    let lang = tree_sitter_javascript::language();
    let result = calculate_js_complexity_from_source(code, lang).unwrap();

    let func = find_fn(&result, "abs");
    // Base(1) + ternary(1) = 2
    assert_eq!(func.metrics.cyclomatic, 2);
}

#[test]
fn test_js_try_catch() {
    let code = r#"
function safe(fn) {
    try {
        return fn();
    } catch (e) {
        return null;
    }
}
"#;
    let lang = tree_sitter_javascript::language();
    let result = calculate_js_complexity_from_source(code, lang).unwrap();

    let func = find_fn(&result, "safe");
    // Base(1) + catch(1) = 2
    assert_eq!(func.metrics.cyclomatic, 2);
}

#[test]
fn test_js_switch_case() {
    let code = r#"
function dayName(num) {
    switch (num) {
        case 1: return "Mon";
        case 2: return "Tue";
        case 3: return "Wed";
        default: return "Unknown";
    }
}
"#;
    let lang = tree_sitter_javascript::language();
    let result = calculate_js_complexity_from_source(code, lang).unwrap();

    let func = find_fn(&result, "dayName");
    // Base(1) + case(1) + case(1) + case(1) + default(1) = 5
    assert!(func.metrics.cyclomatic >= 4);
}

#[test]
fn test_js_multiple_functions() {
    let code = r#"
function first(x) {
    return x + 1;
}

function second(x) {
    if (x > 0) {
        return x * 2;
    }
    return 0;
}

function third(x, y) {
    if (x > 0 && y > 0) {
        return x + y;
    }
    return 0;
}
"#;
    let lang = tree_sitter_javascript::language();
    let result = calculate_js_complexity_from_source(code, lang).unwrap();

    let first = find_fn(&result, "first");
    assert_eq!(first.metrics.cyclomatic, 1);

    let second = find_fn(&result, "second");
    assert_eq!(second.metrics.cyclomatic, 2);

    let third = find_fn(&result, "third");
    assert!(third.metrics.cyclomatic >= 3); // if + &&
}

#[test]
fn test_js_arrow_function() {
    let code = r#"
const multiply = (a, b) => {
    if (a === 0 || b === 0) {
        return 0;
    }
    return a * b;
};
"#;
    let lang = tree_sitter_javascript::language();
    let result = calculate_js_complexity_from_source(code, lang).unwrap();

    // Arrow function should be detected
    assert!(!result.functions.is_empty());
    let arrow_fn = &result.functions[0];
    // Base(1) + if(1) + ||(1) = 3
    assert!(arrow_fn.metrics.cyclomatic >= 2);
}

#[test]
fn test_js_lines_of_code() {
    let code = r#"
function example(x) {
    const a = 1;
    const b = 2;
    return a + b + x;
}
"#;
    let lang = tree_sitter_javascript::language();
    let result = calculate_js_complexity_from_source(code, lang).unwrap();

    let func = find_fn(&result, "example");
    // Lines: function, const a, const b, return, } = 5
    assert!(func.metrics.lines_of_code >= 4);
}

#[test]
fn test_js_cognitive_complexity() {
    let code = r#"
function deeply_nested(a, b, c) {
    if (a) {
        if (b) {
            if (c) {
                return "all true";
            }
        }
    }
    return "not all";
}
"#;
    let lang = tree_sitter_javascript::language();
    let result = calculate_js_complexity_from_source(code, lang).unwrap();

    let func = find_fn(&result, "deeply_nested");
    // Cognitive: if(1+0) + if(1+1) + if(1+2) = 6
    assert!(func.metrics.cognitive >= 3);
    assert!(func.metrics.max_nesting >= 3);
}

// ============================================================================
// TypeScript Complexity Tests
// ============================================================================

#[test]
fn test_ts_typed_function() {
    let code = r#"
function processData(input: string): number {
    if (input.length > 10) {
        return input.length * 2;
    }
    return input.length;
}
"#;
    let lang = tree_sitter_typescript::language_typescript();
    let result = calculate_js_complexity_from_source(code, lang).unwrap();

    let func = find_fn(&result, "processData");
    assert_eq!(func.metrics.cyclomatic, 2);
}

// ============================================================================
// Rust Complexity Tests
// ============================================================================

#[test]
fn test_rust_simple_function() {
    let code = r#"
fn add(a: i32, b: i32) -> i32 {
    a + b
}
"#;
    let result = calculate_rust_complexity_from_source(code).unwrap();

    let func = find_fn(&result, "add");
    assert_eq!(func.metrics.cyclomatic, 1);
}

#[test]
fn test_rust_if_expression() {
    let code = r#"
fn check(x: i32) -> &'static str {
    if x > 0 {
        "positive"
    } else {
        "non-positive"
    }
}
"#;
    let result = calculate_rust_complexity_from_source(code).unwrap();

    let func = find_fn(&result, "check");
    // Base(1) + if(1) + else(1) = 3
    assert!(func.metrics.cyclomatic >= 2);
}

#[test]
fn test_rust_match_expression() {
    let code = r#"
fn describe(x: i32) -> &'static str {
    match x {
        0 => "zero",
        1..=9 => "single digit",
        _ => "multi digit",
    }
}
"#;
    let result = calculate_rust_complexity_from_source(code).unwrap();

    let func = find_fn(&result, "describe");
    // Base(1) + arm(1) + arm(1) + arm(1) = 4
    assert!(func.metrics.cyclomatic >= 3);
}

#[test]
fn test_rust_for_loop() {
    let code = r#"
fn sum(values: &[i32]) -> i32 {
    let mut total = 0;
    for v in values {
        total += v;
    }
    total
}
"#;
    let result = calculate_rust_complexity_from_source(code).unwrap();

    let func = find_fn(&result, "sum");
    // Base(1) + for(1) = 2
    assert_eq!(func.metrics.cyclomatic, 2);
}

#[test]
fn test_rust_while_loop() {
    let code = r#"
fn countdown(mut n: i32) {
    while n > 0 {
        println!("{}", n);
        n -= 1;
    }
}
"#;
    let result = calculate_rust_complexity_from_source(code).unwrap();

    let func = find_fn(&result, "countdown");
    // Base(1) + while(1) = 2
    assert_eq!(func.metrics.cyclomatic, 2);
}

#[test]
fn test_rust_loop_expression() {
    let code = r#"
fn find_first(values: &[i32], target: i32) -> Option<usize> {
    let mut i = 0;
    loop {
        if i >= values.len() {
            return None;
        }
        if values[i] == target {
            return Some(i);
        }
        i += 1;
    }
}
"#;
    let result = calculate_rust_complexity_from_source(code).unwrap();

    let func = find_fn(&result, "find_first");
    // Base(1) + loop(1) + if(1) + if(1) = 4
    assert!(func.metrics.cyclomatic >= 3);
}

#[test]
fn test_rust_logical_operators() {
    let code = r#"
fn validate(x: i32, y: i32) -> bool {
    if x > 0 && y > 0 {
        true
    } else if x < 0 || y < 0 {
        false
    } else {
        x == y
    }
}
"#;
    let result = calculate_rust_complexity_from_source(code).unwrap();

    let func = find_fn(&result, "validate");
    // Base(1) + if(1) + &&(1) + else_if(1) + ||(1) + else(1) = 6
    assert!(func.metrics.cyclomatic >= 4);
}

#[test]
fn test_rust_nested_control_flow() {
    let code = r#"
fn complex(a: bool, b: bool, c: bool) -> &'static str {
    if a {
        if b {
            if c {
                "all true"
            } else {
                "a and b"
            }
        } else {
            "only a"
        }
    } else {
        "not a"
    }
}
"#;
    let result = calculate_rust_complexity_from_source(code).unwrap();

    let func = find_fn(&result, "complex");
    assert!(func.metrics.max_nesting >= 3);
    assert!(func.metrics.cognitive >= 3);
}

#[test]
fn test_rust_multiple_functions() {
    let code = r#"
fn simple() -> i32 {
    42
}

fn with_branch(x: i32) -> i32 {
    if x > 0 { x } else { -x }
}

pub fn with_loop(n: i32) -> i32 {
    let mut sum = 0;
    for i in 0..n {
        sum += i;
    }
    sum
}
"#;
    let result = calculate_rust_complexity_from_source(code).unwrap();

    let simple = find_fn(&result, "simple");
    assert_eq!(simple.metrics.cyclomatic, 1);

    let with_branch = find_fn(&result, "with_branch");
    assert!(with_branch.metrics.cyclomatic >= 2);

    let with_loop = find_fn(&result, "with_loop");
    assert_eq!(with_loop.metrics.cyclomatic, 2);
}

#[test]
fn test_rust_lines_of_code() {
    let code = r#"
fn example(x: i32) -> i32 {
    let a = 1;
    let b = 2;
    a + b + x
}
"#;
    let result = calculate_rust_complexity_from_source(code).unwrap();

    let func = find_fn(&result, "example");
    assert!(func.metrics.lines_of_code >= 4);
}

// ============================================================================
// File-level Metrics Tests
// ============================================================================

#[test]
fn test_file_level_metrics_js() {
    let code = r#"
function a() { return 1; }
function b() { if (true) { return 2; } return 0; }
function c() { for (let i = 0; i < 10; i++) { } }
"#;
    let lang = tree_sitter_javascript::language();
    let result = calculate_js_complexity_from_source(code, lang).unwrap();

    // File metrics should aggregate
    assert!(result.file_metrics.cyclomatic >= 3);
}

#[test]
fn test_file_level_metrics_rust() {
    let code = r#"
fn a() -> i32 { 1 }
fn b(x: bool) -> i32 { if x { 2 } else { 0 } }
fn c() { for _ in 0..10 { } }
"#;
    let result = calculate_rust_complexity_from_source(code).unwrap();

    assert!(result.file_metrics.cyclomatic >= 3);
}
