use codebase_analysis::parser::extract_python_imports_from_source;
use codebase_analysis::symbols::extract_python_symbols_from_source;
use codebase_analysis::complexity::calculate_python_complexity_from_source;

// ============================================================================
// Import Tests
// ============================================================================

#[test]
fn test_python_simple_import() {
    let source = "import os";
    let imports = extract_python_imports_from_source(source).unwrap();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].source, "os");
    assert!(imports[0].is_external);
}

#[test]
fn test_python_multiple_imports() {
    let source = r#"
import os
import sys
import json
"#;
    let imports = extract_python_imports_from_source(source).unwrap();
    assert_eq!(imports.len(), 3);
    assert_eq!(imports[0].source, "os");
    assert_eq!(imports[1].source, "sys");
    assert_eq!(imports[2].source, "json");
}

#[test]
fn test_python_import_with_alias() {
    let source = "import numpy as np";
    let imports = extract_python_imports_from_source(source).unwrap();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].source, "numpy");
}

#[test]
fn test_python_from_import() {
    let source = "from pathlib import Path";
    let imports = extract_python_imports_from_source(source).unwrap();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].source, "pathlib");
}

#[test]
fn test_python_from_import_multiple() {
    let source = "from typing import List, Dict, Optional";
    let imports = extract_python_imports_from_source(source).unwrap();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].source, "typing");
}

#[test]
fn test_python_relative_import_single_dot() {
    let source = "from . import utils";
    let imports = extract_python_imports_from_source(source).unwrap();
    assert_eq!(imports.len(), 1);
    assert!(imports[0].source.starts_with('.'));
    assert!(!imports[0].is_external);
}

#[test]
fn test_python_relative_import_double_dot() {
    let source = "from ..models import User";
    let imports = extract_python_imports_from_source(source).unwrap();
    assert_eq!(imports.len(), 1);
    assert!(imports[0].source.starts_with(".."));
    assert!(!imports[0].is_external);
}

#[test]
fn test_python_relative_import_submodule() {
    let source = "from .helpers import calculate";
    let imports = extract_python_imports_from_source(source).unwrap();
    assert_eq!(imports.len(), 1);
    assert!(imports[0].source.starts_with('.'));
    assert!(!imports[0].is_external);
}

#[test]
fn test_python_dotted_import() {
    let source = "import os.path";
    let imports = extract_python_imports_from_source(source).unwrap();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].source, "os.path");
}

#[test]
fn test_python_mixed_imports() {
    let source = r#"
import os
from pathlib import Path
from . import utils
from ..models import User
import json
"#;
    let imports = extract_python_imports_from_source(source).unwrap();
    assert_eq!(imports.len(), 5);
}

// ============================================================================
// Symbol Tests
// ============================================================================

#[test]
fn test_python_function_extraction() {
    let source = r#"
def hello():
    pass

def greet(name):
    print(f"Hello, {name}!")
"#;
    let symbols = extract_python_symbols_from_source(source).unwrap();
    assert_eq!(symbols.functions.len(), 2);
    assert_eq!(symbols.functions[0].name, "hello");
    assert_eq!(symbols.functions[1].name, "greet");
}

#[test]
fn test_python_async_function() {
    let source = r#"
async def fetch_data():
    await some_api()

async def process():
    return await fetch_data()
"#;
    let symbols = extract_python_symbols_from_source(source).unwrap();
    assert_eq!(symbols.functions.len(), 2);
    assert_eq!(symbols.functions[0].name, "fetch_data");
    assert_eq!(symbols.functions[1].name, "process");
}

#[test]
fn test_python_class_extraction() {
    let source = r#"
class MyClass:
    def __init__(self):
        pass

    def method(self):
        pass
"#;
    let symbols = extract_python_symbols_from_source(source).unwrap();
    assert_eq!(symbols.classes.len(), 1);
    assert_eq!(symbols.classes[0].name, "MyClass");
    // Class methods are tracked separately in functions list
}

#[test]
fn test_python_multiple_classes() {
    let source = r#"
class User:
    def __init__(self, name):
        self.name = name

class Admin(User):
    def __init__(self, name, role):
        super().__init__(name)
        self.role = role
"#;
    let symbols = extract_python_symbols_from_source(source).unwrap();
    assert_eq!(symbols.classes.len(), 2);
    assert_eq!(symbols.classes[0].name, "User");
    assert_eq!(symbols.classes[1].name, "Admin");
}

#[test]
fn test_python_decorated_function() {
    let source = r#"
@decorator
def decorated_func():
    pass

@property
def my_property(self):
    return self._value
"#;
    let symbols = extract_python_symbols_from_source(source).unwrap();
    assert_eq!(symbols.functions.len(), 2);
}

#[test]
fn test_python_mixed_symbols() {
    let source = r#"
import os

def standalone_function():
    pass

class MyClass:
    def method(self):
        pass

async def async_func():
    pass
"#;
    let symbols = extract_python_symbols_from_source(source).unwrap();
    // standalone_function, async_func, and method are all tracked as functions
    assert!(symbols.functions.len() >= 2);
    assert_eq!(symbols.classes.len(), 1);
}

// ============================================================================
// Complexity Tests
// ============================================================================

#[test]
fn test_python_simple_function_complexity() {
    let source = r#"
def simple():
    return 42
"#;
    let complexity = calculate_python_complexity_from_source(source).unwrap();
    assert_eq!(complexity.functions.len(), 1);
    assert_eq!(complexity.functions[0].name, "simple");
    // Simple function: base complexity = 1
    assert!(complexity.functions[0].metrics.cyclomatic >= 1);
}

#[test]
fn test_python_if_complexity() {
    let source = r#"
def with_if(x):
    if x > 0:
        return "positive"
    else:
        return "non-positive"
"#;
    let complexity = calculate_python_complexity_from_source(source).unwrap();
    assert_eq!(complexity.functions.len(), 1);
    // 1 base + 1 for if = 2
    assert!(complexity.functions[0].metrics.cyclomatic >= 2);
}

#[test]
fn test_python_loop_complexity() {
    let source = r#"
def with_loops():
    for i in range(10):
        while True:
            break
"#;
    let complexity = calculate_python_complexity_from_source(source).unwrap();
    assert_eq!(complexity.functions.len(), 1);
    // 1 base + 1 for + 1 while = 3
    assert!(complexity.functions[0].metrics.cyclomatic >= 3);
}

#[test]
fn test_python_try_except_complexity() {
    let source = r#"
def with_exception_handling():
    try:
        risky_operation()
    except ValueError:
        handle_value_error()
    except Exception:
        handle_generic()
"#;
    let complexity = calculate_python_complexity_from_source(source).unwrap();
    assert_eq!(complexity.functions.len(), 1);
    // 1 base + 2 except clauses = 3
    assert!(complexity.functions[0].metrics.cyclomatic >= 3);
}

#[test]
fn test_python_boolean_operator_complexity() {
    let source = r#"
def with_boolean_ops(a, b, c):
    if a and b or c:
        return True
    return False
"#;
    let complexity = calculate_python_complexity_from_source(source).unwrap();
    assert_eq!(complexity.functions.len(), 1);
    // Boolean operators add to complexity
    assert!(complexity.functions[0].metrics.cyclomatic >= 2);
}

#[test]
fn test_python_nested_complexity() {
    let source = r#"
def deeply_nested(items):
    for item in items:
        if item.active:
            for sub in item.subs:
                if sub.valid:
                    process(sub)
"#;
    let complexity = calculate_python_complexity_from_source(source).unwrap();
    assert_eq!(complexity.functions.len(), 1);
    // High nesting = high cognitive complexity
    assert!(complexity.functions[0].metrics.cognitive >= 4);
}

#[test]
fn test_python_ternary_complexity() {
    let source = r#"
def with_ternary(x):
    return "yes" if x else "no"
"#;
    let complexity = calculate_python_complexity_from_source(source).unwrap();
    assert_eq!(complexity.functions.len(), 1);
    // Conditional expression adds complexity
    assert!(complexity.functions[0].metrics.cyclomatic >= 2);
}

#[test]
fn test_python_class_method_complexity() {
    let source = r#"
class Calculator:
    def calculate(self, a, b, op):
        if op == "add":
            return a + b
        elif op == "sub":
            return a - b
        elif op == "mul":
            return a * b
        else:
            return a / b
"#;
    let complexity = calculate_python_complexity_from_source(source).unwrap();
    // Should find the class method
    assert!(!complexity.functions.is_empty());
}

#[test]
fn test_python_file_aggregate_complexity() {
    let source = r#"
def func1():
    if True:
        pass

def func2():
    for i in range(10):
        if i > 5:
            pass
"#;
    let complexity = calculate_python_complexity_from_source(source).unwrap();
    assert_eq!(complexity.functions.len(), 2);
    // file_metrics contains aggregated complexity for the whole file
    assert!(complexity.file_metrics.cyclomatic >= 4);
}
