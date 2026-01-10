use codebase_analysis::parser::extract_astro_imports;
use codebase_analysis::symbols::{
    extract_astro_symbols_from_source, extract_astro_symbols_with_calls_from_source,
};

// ============================================================================
// Import Tests
// ============================================================================

#[test]
fn test_astro_frontmatter_imports() {
    let code = r#"---
import Header from '../components/Header.astro';
import { formatDate } from '../utils/helpers';
import Layout from '../layouts/Layout.astro';
---

<Layout>
  <Header />
</Layout>
"#;
    let imports = extract_astro_imports(code).unwrap();

    assert_eq!(imports.len(), 3, "Should detect 3 frontmatter imports");

    let sources: Vec<&str> = imports.iter().map(|i| i.source.as_str()).collect();
    assert!(sources.contains(&"../components/Header.astro"), "Should detect Header.astro");
    assert!(sources.contains(&"../utils/helpers"), "Should detect helpers");
    assert!(sources.contains(&"../layouts/Layout.astro"), "Should detect Layout.astro");
}

#[test]
fn test_astro_script_imports() {
    let code = r#"---
const title = "Hello";
---

<h1>{title}</h1>

<script>
import { initAnalytics } from '../utils/analytics';
import { trackEvent } from './tracker';

initAnalytics();
</script>
"#;
    let imports = extract_astro_imports(code).unwrap();

    assert_eq!(imports.len(), 2, "Should detect 2 script imports");

    let sources: Vec<&str> = imports.iter().map(|i| i.source.as_str()).collect();
    assert!(sources.contains(&"../utils/analytics"), "Should detect analytics import");
    assert!(sources.contains(&"./tracker"), "Should detect tracker import");
}

#[test]
fn test_astro_component_import() {
    let code = r#"---
import Button from '../components/Button.astro';
import Card from '../components/Card.astro';
import Icon from '../components/Icon.astro';
---

<div>
  <Card>
    <Button>Click me</Button>
    <Icon name="star" />
  </Card>
</div>
"#;
    let imports = extract_astro_imports(code).unwrap();

    assert_eq!(imports.len(), 3, "Should detect 3 component imports");

    // All should be relative imports
    assert!(imports.iter().all(|i| !i.is_external), "Component imports should be relative");
}

#[test]
fn test_astro_mixed_imports() {
    let code = r#"---
// Frontmatter
import Layout from '../layouts/Layout.astro';
import { formatDate } from '../utils/helpers';
import React from 'react';
---

<Layout>
  <h1>Title</h1>
</Layout>

<script>
  // Client-side
  import { animate } from 'motion';
  import { setupListeners } from '../utils/events';
</script>
"#;
    let imports = extract_astro_imports(code).unwrap();

    // Count imports
    let relative_count = imports.iter().filter(|i| !i.is_external).count();
    let external_count = imports.iter().filter(|i| i.is_external).count();

    assert!(relative_count >= 3, "Should have at least 3 relative imports");
    assert!(external_count >= 2, "Should have at least 2 external imports (react, motion)");

    // Check specific imports
    let sources: Vec<&str> = imports.iter().map(|i| i.source.as_str()).collect();
    assert!(sources.contains(&"react"), "Should detect react");
    assert!(sources.contains(&"motion"), "Should detect motion");
}

#[test]
fn test_astro_no_frontmatter() {
    let code = r#"<html>
<head>
  <title>Static Page</title>
</head>
<body>
  <h1>Hello</h1>
</body>
</html>

<script>
import { init } from './init';
init();
</script>
"#;
    let imports = extract_astro_imports(code).unwrap();

    assert_eq!(imports.len(), 1, "Should detect 1 script import even without frontmatter");
    assert_eq!(imports[0].source, "./init");
}

#[test]
fn test_astro_empty_frontmatter() {
    let code = r#"---
---

<div>Content only</div>
"#;
    let imports = extract_astro_imports(code).unwrap();

    assert_eq!(imports.len(), 0, "Should have no imports with empty frontmatter");
}

// ============================================================================
// Symbol Extraction Tests
// ============================================================================

#[test]
fn test_astro_frontmatter_symbols() {
    let code = r#"---
import { useTranslations } from '../i18n';

function formatTitle(title: string): string {
    return title.toUpperCase();
}

function processData(data: string): string {
    return formatTitle(data);
}
---

<h1>{processData('hello')}</h1>
"#;
    let symbols = extract_astro_symbols_from_source(code).unwrap();

    // Should detect the functions
    assert_eq!(symbols.functions.len(), 2, "Should detect 2 functions");
    let func_names: Vec<&str> = symbols.functions.iter().map(|f| f.name.as_str()).collect();
    assert!(func_names.contains(&"formatTitle"), "Should detect formatTitle");
    assert!(func_names.contains(&"processData"), "Should detect processData");
}

#[test]
fn test_astro_frontmatter_function_calls() {
    let code = r#"---
import { useTranslations } from '../i18n';

const locale = Astro.currentLocale ?? 'en';
const t = useTranslations(locale);

function getData() {
    const result = fetchData();
    const processed = processResult(result);
    return formatOutput(processed);
}
---

<div>{getData()}</div>
"#;
    let symbols = extract_astro_symbols_with_calls_from_source(code).unwrap();

    // Should detect getData function + <module> for top-level calls
    assert_eq!(symbols.functions.len(), 2, "Should detect getData + <module>");

    let get_data = symbols.functions.iter().find(|f| f.name == "getData").expect("Should find getData");
    let module = symbols.functions.iter().find(|f| f.name == "<module>").expect("Should find <module>");

    // Should detect function calls within getData
    assert!(get_data.calls.contains(&"fetchData".to_string()), "Should detect fetchData call");
    assert!(get_data.calls.contains(&"processResult".to_string()), "Should detect processResult call");
    assert!(get_data.calls.contains(&"formatOutput".to_string()), "Should detect formatOutput call");

    // Should detect top-level call to useTranslations in <module>
    assert!(module.calls.contains(&"useTranslations".to_string()), "Should detect useTranslations in <module>");
}

#[test]
fn test_astro_script_symbols() {
    let code = r#"---
const serverVar = "server";
---

<h1>Title</h1>

<script>
const clientVar = "client";

function handleClick() {
    console.log("clicked");
    trackEvent("click");
}

document.addEventListener("click", handleClick);
</script>
"#;
    let symbols = extract_astro_symbols_with_calls_from_source(code).unwrap();

    // Should detect function in script tag
    let func_names: Vec<&str> = symbols.functions.iter().map(|f| f.name.as_str()).collect();
    assert!(func_names.contains(&"handleClick"), "Should detect handleClick from script tag");

    // Should detect calls within handleClick
    let handle_click = symbols.functions.iter().find(|f| f.name == "handleClick").unwrap();
    assert!(handle_click.calls.contains(&"console.log".to_string()), "Should detect console.log call");
    assert!(handle_click.calls.contains(&"trackEvent".to_string()), "Should detect trackEvent call");
}

#[test]
fn test_astro_line_numbers_adjusted() {
    let code = r#"---
// Line 2: comment
// Line 3: comment
function myFunc() {
    return 42;
}
---

<div></div>
"#;
    let symbols = extract_astro_symbols_from_source(code).unwrap();

    assert_eq!(symbols.functions.len(), 1);
    // Function starts at line 4 in the original file (after ---, and 2 comments)
    assert_eq!(symbols.functions[0].line, 4, "Line number should be adjusted for frontmatter offset");
}

#[test]
fn test_astro_class_and_interface() {
    let code = r#"---
interface PageProps {
    title: string;
    description: string;
}

class PageBuilder {
    private props: PageProps;

    constructor(props: PageProps) {
        this.props = props;
    }

    build(): string {
        return this.props.title;
    }
}

const builder = new PageBuilder({ title: "Test", description: "Desc" });
---

<div>{builder.build()}</div>
"#;
    let symbols = extract_astro_symbols_from_source(code).unwrap();

    // Should detect interface
    assert!(symbols.types.len() >= 1, "Should detect interface");
    let type_names: Vec<&str> = symbols.types.iter().map(|t| t.name.as_str()).collect();
    assert!(type_names.contains(&"PageProps"), "Should detect PageProps interface");

    // Should detect class
    assert!(symbols.classes.len() >= 1, "Should detect class");
    let class_names: Vec<&str> = symbols.classes.iter().map(|c| c.name.as_str()).collect();
    assert!(class_names.contains(&"PageBuilder"), "Should detect PageBuilder class");
}
