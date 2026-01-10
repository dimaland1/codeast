use codebase_analysis::parser::extract_imports_from_source;
use tree_sitter::Language;

fn js_lang() -> Language {
    tree_sitter_javascript::language()
}

#[test]
fn test_es6_import() {
    let code = r#"import React from 'react';"#;
    let imports = extract_imports_from_source(code, js_lang()).unwrap();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].source, "react");
    assert!(imports[0].is_external);
}

#[test]
fn test_relative_import() {
    let code = r#"import { foo } from './utils';"#;
    let imports = extract_imports_from_source(code, js_lang()).unwrap();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].source, "./utils");
    assert!(!imports[0].is_external);
}

#[test]
fn test_require() {
    let code = r#"const fs = require('fs');"#;
    let imports = extract_imports_from_source(code, js_lang()).unwrap();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].source, "fs");
    assert!(imports[0].is_external);
}

#[test]
fn test_multiple_imports() {
    let code = r#"
import React from 'react';
import { useState } from 'react';
import * as utils from './utils';
const path = require('path');
"#;
    let imports = extract_imports_from_source(code, js_lang()).unwrap();
    assert_eq!(imports.len(), 4);
}
