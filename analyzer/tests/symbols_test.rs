use codebase_analysis::symbols::{
    extract_js_symbols_from_source, extract_rust_symbols_from_source,
};

// ============================================================================
// TypeScript/JavaScript Symbol Tests
// ============================================================================

#[test]
fn test_ts_exported_function() {
    let code = r#"
export function processData(input: string): string {
    return input.toUpperCase();
}

export const handleClick = () => {
    console.log("clicked");
};
"#;
    let language = tree_sitter_typescript::language_typescript();
    let symbols = extract_js_symbols_from_source(code, language).unwrap();

    // Both should be detected as functions (regular function + arrow function)
    assert_eq!(symbols.functions.len(), 2, "Should detect 2 exported functions");

    let process_data = symbols.functions.iter().find(|f| f.name == "processData").unwrap();
    assert_eq!(process_data.exported, Some(true));

    let handle_click = symbols.functions.iter().find(|f| f.name == "handleClick").unwrap();
    assert_eq!(handle_click.exported, Some(true), "handleClick arrow function should be exported");

    assert_eq!(symbols.variables.len(), 0, "Should have no variables (arrow functions are detected as functions)");
}

#[test]
fn test_ts_private_function() {
    let code = r#"
function privateHelper(x: number): number {
    return x * 2;
}

export function publicApi(x: number): number {
    return privateHelper(x);
}
"#;
    let language = tree_sitter_typescript::language_typescript();
    let symbols = extract_js_symbols_from_source(code, language).unwrap();

    assert_eq!(symbols.functions.len(), 2, "Should detect 2 functions");

    let private_fn = symbols.functions.iter().find(|f| f.name == "privateHelper").unwrap();
    assert_eq!(private_fn.exported, Some(false), "privateHelper should not be exported");

    let public_fn = symbols.functions.iter().find(|f| f.name == "publicApi").unwrap();
    assert_eq!(public_fn.exported, Some(true), "publicApi should be exported");
}

#[test]
fn test_ts_interface_and_type() {
    let code = r#"
export interface User {
    id: number;
    name: string;
}

export type Status = "active" | "inactive";

interface InternalConfig {
    debug: boolean;
}

type PrivateId = string;
"#;
    let language = tree_sitter_typescript::language_typescript();
    let symbols = extract_js_symbols_from_source(code, language).unwrap();

    assert_eq!(symbols.types.len(), 4, "Should detect 4 types/interfaces");

    let exported_types: Vec<_> = symbols.types.iter().filter(|t| t.exported == Some(true)).collect();
    assert_eq!(exported_types.len(), 2, "Should have 2 exported types");

    let type_names: Vec<&str> = exported_types.iter().map(|t| t.name.as_str()).collect();
    assert!(type_names.contains(&"User"), "Should detect User interface");
    assert!(type_names.contains(&"Status"), "Should detect Status type");
}

#[test]
fn test_ts_class_and_enum() {
    let code = r#"
export class UserService {
    getUser(id: number) {
        return { id, name: "John" };
    }
}

class PrivateHelper {
    help() {}
}

export enum Status {
    Active,
    Inactive,
}

enum InternalState {
    Loading,
    Ready,
}
"#;
    let language = tree_sitter_typescript::language_typescript();
    let symbols = extract_js_symbols_from_source(code, language).unwrap();

    assert_eq!(symbols.classes.len(), 2, "Should detect 2 classes");

    let exported_class = symbols.classes.iter().find(|c| c.name == "UserService").unwrap();
    assert_eq!(exported_class.exported, Some(true));

    let private_class = symbols.classes.iter().find(|c| c.name == "PrivateHelper").unwrap();
    assert_eq!(private_class.exported, Some(false));

    assert_eq!(symbols.enums.len(), 2, "Should detect 2 enums");

    let exported_enum = symbols.enums.iter().find(|e| e.name == "Status").unwrap();
    assert_eq!(exported_enum.exported, Some(true));

    let private_enum = symbols.enums.iter().find(|e| e.name == "InternalState").unwrap();
    assert_eq!(private_enum.exported, Some(false));
}

// ============================================================================
// Rust Symbol Tests
// ============================================================================

#[test]
fn test_rust_pub_function() {
    let code = r#"
pub fn public_api(input: &str) -> String {
    input.to_uppercase()
}

fn private_helper(x: i32) -> i32 {
    x * 2
}

pub fn another_public() {}
"#;
    let symbols = extract_rust_symbols_from_source(code).unwrap();

    assert_eq!(symbols.functions.len(), 3, "Should detect 3 functions");

    let public_fns: Vec<_> = symbols.functions.iter().filter(|f| f.public == Some(true)).collect();
    assert_eq!(public_fns.len(), 2, "Should have 2 public functions");

    let private_fn = symbols.functions.iter().find(|f| f.name == "private_helper").unwrap();
    assert_eq!(private_fn.public, Some(false), "private_helper should be private");
}

#[test]
fn test_rust_struct() {
    let code = r#"
pub struct Config {
    pub name: String,
    debug: bool,
}

struct PrivateData {
    value: i32,
}

pub struct PublicResult {
    success: bool,
}
"#;
    let symbols = extract_rust_symbols_from_source(code).unwrap();

    assert_eq!(symbols.structs.len(), 3, "Should detect 3 structs");

    let public_structs: Vec<_> = symbols.structs.iter().filter(|s| s.public == Some(true)).collect();
    assert_eq!(public_structs.len(), 2, "Should have 2 public structs");

    let struct_names: Vec<&str> = public_structs.iter().map(|s| s.name.as_str()).collect();
    assert!(struct_names.contains(&"Config"), "Should detect Config");
    assert!(struct_names.contains(&"PublicResult"), "Should detect PublicResult");

    let private_struct = symbols.structs.iter().find(|s| s.name == "PrivateData").unwrap();
    assert_eq!(private_struct.public, Some(false));
}

#[test]
fn test_rust_enum() {
    let code = r#"
pub enum Status {
    Active,
    Inactive,
    Pending,
}

enum InternalState {
    Loading,
    Ready,
    Error(String),
}
"#;
    let symbols = extract_rust_symbols_from_source(code).unwrap();

    assert_eq!(symbols.enums.len(), 2, "Should detect 2 enums");

    let public_enum = symbols.enums.iter().find(|e| e.name == "Status").unwrap();
    assert_eq!(public_enum.public, Some(true));

    let private_enum = symbols.enums.iter().find(|e| e.name == "InternalState").unwrap();
    assert_eq!(private_enum.public, Some(false));
}

#[test]
fn test_rust_trait() {
    let code = r#"
pub trait Processor {
    fn process(&self, input: &str) -> String;
}

trait InternalValidator {
    fn validate(&self) -> bool;
}

pub trait Serializable {
    fn serialize(&self) -> Vec<u8>;
}
"#;
    let symbols = extract_rust_symbols_from_source(code).unwrap();

    assert_eq!(symbols.traits.len(), 3, "Should detect 3 traits");

    let public_traits: Vec<_> = symbols.traits.iter().filter(|t| t.public == Some(true)).collect();
    assert_eq!(public_traits.len(), 2, "Should have 2 public traits");

    let private_trait = symbols.traits.iter().find(|t| t.name == "InternalValidator").unwrap();
    assert_eq!(private_trait.public, Some(false));
}

#[test]
fn test_rust_mixed_symbols() {
    let code = r#"
pub struct Config {
    name: String,
}

pub enum Status {
    Ok,
    Error,
}

pub trait Handler {
    fn handle(&self);
}

pub fn process(config: &Config) -> Status {
    Status::Ok
}

fn helper() {}

struct Private {}
"#;
    let symbols = extract_rust_symbols_from_source(code).unwrap();

    // Count public vs private
    let pub_functions = symbols.functions.iter().filter(|f| f.public == Some(true)).count();
    let priv_functions = symbols.functions.iter().filter(|f| f.public == Some(false)).count();

    assert_eq!(pub_functions, 1, "Should have 1 public function");
    assert_eq!(priv_functions, 1, "Should have 1 private function");

    assert_eq!(symbols.structs.len(), 2);
    assert_eq!(symbols.enums.len(), 1);
    assert_eq!(symbols.traits.len(), 1);
}

#[test]
fn test_symbol_line_numbers() {
    let code = r#"pub fn first() {}

pub fn second() {}

pub fn third() {}
"#;
    let symbols = extract_rust_symbols_from_source(code).unwrap();

    assert_eq!(symbols.functions.len(), 3);
    assert_eq!(symbols.functions[0].line, 1, "first should be on line 1");
    assert_eq!(symbols.functions[1].line, 3, "second should be on line 3");
    assert_eq!(symbols.functions[2].line, 5, "third should be on line 5");
}

// ============================================================================
// Arrow Function Detection Tests
// ============================================================================

fn ts_lang() -> tree_sitter::Language {
    tree_sitter_typescript::language_typescript()
}

#[test]
fn test_ts_exported_arrow_function() {
    let code = r#"
export const add = (a: number, b: number) => a + b;
export const multiply = function(a: number, b: number) { return a * b; };
export const asyncFn = async () => { await fetch('/api'); };
const internalFn = () => console.log('internal');
export const regularVar = 42;
"#;
    let symbols = extract_js_symbols_from_source(code, ts_lang()).unwrap();

    // Should detect 4 functions (3 exported + 1 internal)
    assert_eq!(symbols.functions.len(), 4, "Should detect 4 functions");
    assert!(symbols.functions.iter().any(|f| f.name == "add" && f.exported == Some(true)), "add should be exported");
    assert!(symbols.functions.iter().any(|f| f.name == "multiply" && f.exported == Some(true)), "multiply should be exported");
    assert!(symbols.functions.iter().any(|f| f.name == "asyncFn" && f.exported == Some(true)), "asyncFn should be exported");
    assert!(symbols.functions.iter().any(|f| f.name == "internalFn" && f.exported == Some(false)), "internalFn should not be exported");

    // regularVar should still be a variable
    assert_eq!(symbols.variables.len(), 1, "Should have 1 variable");
    assert!(symbols.variables.iter().any(|v| v.name == "regularVar"), "regularVar should be a variable");
}

#[test]
fn test_wasm_bindgen_style() {
    // Note: Using TypeScript grammar as it correctly parses plain JavaScript
    // and has better export detection
    let code = r#"
export const greet = (name) => wasm.greet(name);
export const calculate = (a, b) => wasm.calculate(a, b);
export const VERSION = "1.0.0";
"#;
    let symbols = extract_js_symbols_from_source(code, ts_lang()).unwrap();

    assert_eq!(symbols.functions.len(), 2, "Should detect 2 functions");
    assert!(symbols.functions.iter().any(|f| f.name == "greet"), "Should detect greet");
    assert!(symbols.functions.iter().any(|f| f.name == "calculate"), "Should detect calculate");

    // VERSION should be a variable
    assert_eq!(symbols.variables.len(), 1, "Should have 1 variable");
    assert!(symbols.variables.iter().any(|v| v.name == "VERSION"), "VERSION should be a variable");
}

#[test]
fn test_function_expression_detection() {
    // Note: Using TypeScript grammar as it correctly parses plain JavaScript
    // and has better export detection
    let code = r#"
export const handler = function() {
    console.log('handling');
};
const privateHandler = function(event) {
    return event.target;
};
export const config = { debug: true };
"#;
    let symbols = extract_js_symbols_from_source(code, ts_lang()).unwrap();

    // handler and privateHandler should be functions
    assert_eq!(symbols.functions.len(), 2, "Should detect 2 functions");
    assert!(symbols.functions.iter().any(|f| f.name == "handler" && f.exported == Some(true)), "handler should be exported");
    assert!(symbols.functions.iter().any(|f| f.name == "privateHandler" && f.exported == Some(false)), "privateHandler should not be exported");

    // config should be a variable (object, not function)
    assert_eq!(symbols.variables.len(), 1, "Should have 1 variable");
    assert!(symbols.variables.iter().any(|v| v.name == "config"), "config should be a variable");
}

#[test]
fn test_mixed_arrow_and_regular_functions() {
    let code = r#"
export function regularExported() { return 1; }
function regularPrivate() { return 2; }
export const arrowExported = () => 3;
const arrowPrivate = () => 4;
export const funcExprExported = function() { return 5; };
const funcExprPrivate = function() { return 6; };
"#;
    let symbols = extract_js_symbols_from_source(code, ts_lang()).unwrap();

    assert_eq!(symbols.functions.len(), 6, "Should detect 6 functions");

    // Check exported functions
    let exported_fns: Vec<_> = symbols.functions.iter().filter(|f| f.exported == Some(true)).collect();
    assert_eq!(exported_fns.len(), 3, "Should have 3 exported functions");

    // Check private functions
    let private_fns: Vec<_> = symbols.functions.iter().filter(|f| f.exported == Some(false)).collect();
    assert_eq!(private_fns.len(), 3, "Should have 3 private functions");

    // Verify names
    assert!(symbols.functions.iter().any(|f| f.name == "regularExported"), "Should detect regularExported");
    assert!(symbols.functions.iter().any(|f| f.name == "regularPrivate"), "Should detect regularPrivate");
    assert!(symbols.functions.iter().any(|f| f.name == "arrowExported"), "Should detect arrowExported");
    assert!(symbols.functions.iter().any(|f| f.name == "arrowPrivate"), "Should detect arrowPrivate");
    assert!(symbols.functions.iter().any(|f| f.name == "funcExprExported"), "Should detect funcExprExported");
    assert!(symbols.functions.iter().any(|f| f.name == "funcExprPrivate"), "Should detect funcExprPrivate");
}
