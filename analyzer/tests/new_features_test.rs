use codebase_analysis::symbols::{extract_js_symbols_from_source, extract_python_symbols_from_source};

#[test]
fn test_typescript_all_features() {
    let source = r#"
/**
 * This is a documented function
 * @param name - The name parameter
 * @returns A greeting string
 */
async function greet(name: string): string {
    return `Hello, ${name}!`;
}

export default function defaultFunc(x: number) {
    return x * 2;
}

export class MyClass {
    static staticMethod(x: number): number {
        return x * 2;
    }

    async asyncMethod(name: string): Promise<string> {
        return `Async: ${name}`;
    }

    regularMethod(a: number, b: string): boolean {
        return a > 0;
    }
}

const arrowFunc = async (a: number, b: string): boolean => {
    return a > 0;
};
"#;

    let language = tree_sitter_typescript::language_typescript();
    let symbols = extract_js_symbols_from_source(source, language).unwrap();

    // Test async function with parameters and return type
    let greet = symbols.functions.iter().find(|f| f.name == "greet").unwrap();
    assert_eq!(greet.is_async, Some(true));
    assert_eq!(greet.parameters.len(), 1);
    assert_eq!(greet.parameters[0].name, "name");
    assert!(greet.parameters[0].param_type.as_ref().unwrap().contains("string"));
    assert!(greet.return_type.as_ref().unwrap().contains("string"));
    assert!(greet.doc_comment.is_some());
    assert!(greet.doc_comment.as_ref().unwrap().contains("documented function"));

    // Test export default
    let default_func = symbols.functions.iter().find(|f| f.name == "defaultFunc").unwrap();
    assert_eq!(default_func.exported, Some(true));
    assert_eq!(default_func.parameters.len(), 1);
    assert_eq!(default_func.parameters[0].name, "x");

    // Test class with methods
    let my_class = symbols.classes.iter().find(|c| c.name == "MyClass").unwrap();
    assert_eq!(my_class.exported, Some(true));
    assert_eq!(my_class.methods.len(), 3);

    // Test static method
    let static_method = my_class.methods.iter().find(|m| m.name == "staticMethod").unwrap();
    assert_eq!(static_method.is_static, Some(true));
    assert_eq!(static_method.parameters.len(), 1);
    assert!(static_method.return_type.as_ref().unwrap().contains("number"));

    // Test async method
    let async_method = my_class.methods.iter().find(|m| m.name == "asyncMethod").unwrap();
    assert_eq!(async_method.is_async, Some(true));
    assert_eq!(async_method.parameters.len(), 1);
    assert!(async_method.return_type.as_ref().unwrap().contains("Promise"));

    // Test regular method
    let regular_method = my_class.methods.iter().find(|m| m.name == "regularMethod").unwrap();
    assert_eq!(regular_method.parameters.len(), 2);
    assert!(regular_method.return_type.as_ref().unwrap().contains("boolean"));

    // Test async arrow function
    let arrow = symbols.functions.iter().find(|f| f.name == "arrowFunc").unwrap();
    assert_eq!(arrow.is_async, Some(true));
    assert_eq!(arrow.parameters.len(), 2);
}

#[test]
fn test_python_all_features() {
    let source = r#"
@decorator1
@decorator2
async def async_decorated_function(param1: str, param2: int):
    """This is a docstring"""
    return param1 * param2

@dataclass
class MyDataClass:
    """A decorated class"""

    def regular_method(self, x: int):
        return x * 2

    @staticmethod
    def static_method(y: int):
        return y + 1

    async def async_method(self):
        return "async"
"#;

    let symbols = extract_python_symbols_from_source(source).unwrap();

    // Test async decorated function
    let func = symbols.functions.iter().find(|f| f.name == "async_decorated_function").unwrap();
    assert_eq!(func.is_async, Some(true));
    assert_eq!(func.decorators.len(), 2);
    assert!(func.decorators.iter().any(|d| d.contains("decorator1")));
    assert!(func.decorators.iter().any(|d| d.contains("decorator2")));
    assert_eq!(func.parameters.len(), 2);
    assert_eq!(func.parameters[0].name, "param1");
    assert_eq!(func.parameters[1].name, "param2");

    // Test decorated class
    let class = symbols.classes.iter().find(|c| c.name == "MyDataClass").unwrap();
    assert_eq!(class.decorators.len(), 1);
    assert!(class.decorators[0].contains("dataclass"));

    // Test class methods
    assert_eq!(class.methods.len(), 3);

    // Test regular method (self should be excluded from parameters)
    let regular = class.methods.iter().find(|m| m.name == "regular_method").unwrap();
    assert_eq!(regular.parameters.len(), 1); // Only x, not self
    assert_eq!(regular.parameters[0].name, "x");

    // Test static method
    let static_m = class.methods.iter().find(|m| m.name == "static_method").unwrap();
    assert_eq!(static_m.is_static, Some(true));
    assert_eq!(static_m.parameters.len(), 1);

    // Test async method
    let async_m = class.methods.iter().find(|m| m.name == "async_method").unwrap();
    assert_eq!(async_m.is_async, Some(true));
    assert_eq!(async_m.parameters.len(), 0); // self is excluded
}
