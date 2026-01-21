# CodeAst

**MCP server for static code analysis** — Returns structured data instead of raw files to reduce context window usage by 10x.

Built with Rust (analyzer) + TypeScript (MCP wrapper).

## Why CodeAst?

When LLMs analyze code, they typically read entire files. CodeAst extracts **only what matters**:

| Without CodeAst | With CodeAst |
|-----------------|--------------|
| Read 500 lines to find functions | Get structured list of symbols |
| Grep entire codebase for callers | Get precise caller locations |
| Manual dependency tracing | Automatic cycle detection |

## Installation

**macOS / Linux:**
```bash
claude mcp add codeast npx codeast
```

**Windows:**
```bash
npm install -g codeast
claude mcp add codeast codeast
```

The analyzer binary is downloaded automatically on first run.

## Tools

| Tool | Description |
|------|-------------|
| `get_symbols` | List functions, classes, types in a file |
| `get_callers` | Find all functions that call a function |
| `get_calls` | Get all functions called by a function |
| `get_imports` | Get imports (internal vs external) |
| `get_imported_by` | Find files that import a file |
| `get_complexity` | Get cyclomatic/cognitive complexity metrics |
| `get_cycles` | Detect circular dependencies |
| `get_duplicates` | Find duplicated code blocks |
| `get_file_info` | Quick file overview |
| `search_files` | Search files by glob pattern |
| `run_tests` | Run tests (auto-detects npm/cargo/pytest) |
| `status` | Check if analyzer is running |

## Supported Languages

- JavaScript / TypeScript / JSX / TSX
- Python
- Rust
- Astro

---

## Contributing

Contributions are welcome! Here's how to get started:

### 1. Fork & Clone

```bash
# Fork the repo on GitHub, then clone your fork
git clone https://github.com/YOUR_USERNAME/codeast.git
cd codeast
```

### 2. Setup Dev Environment

```bash
# Build the Rust analyzer
cd analyzer && cargo build --release

# Build and run MCP server (auto-detects local binary)
cd ../mcp && npm install && npm run build
node dist/mcp/server.js
```

### 3. Make Changes

```bash
# Create a branch for your feature/fix
git checkout -b feature/my-feature

# Make your changes, then commit
git add .
git commit -m "feat: Add my feature"
```

### 4. Open a Pull Request

```bash
# Push to your fork
git push origin feature/my-feature

# Then open a PR on GitHub: https://github.com/dimaland1/codeast/pulls
```

## Enhanced Symbol Analysis

CodeAst now provides rich symbol information with comprehensive metadata:

**Function Symbols Include:**
- ✅ Function name and location
- ✅ Export/visibility status (including `export default`)
- ✅ Full parameter list with TypeScript types
- ✅ Return type annotations (TypeScript)
- ✅ Async/await detection
- ✅ Decorators (`@Controller`, `@Injectable`, etc.)
- ✅ JSDoc/TSDoc comments
- ✅ Complexity metrics
- ✅ Call graph data

**Class Symbols Include:**
- ✅ Class name and location
- ✅ Export status
- ✅ All methods with full signatures
- ✅ Method visibility (static, async)
- ✅ Class decorators
- ✅ Method parameters and return types

**Language Support:**
- JavaScript/TypeScript/JSX/TSX (with full TypeScript type extraction)
- Python (with type hints and decorators)
- Rust (with pub/visibility modifiers)

---

## Recent Improvements

### v1.1.0 - Enhanced Analysis Features

**🐛 Bug Fixes:**
- Fixed `get_callers` to work with and without module prefixes (e.g., `Vec::push` and `push` both work)
- Fixed JavaScript export detection by using TypeScript grammar (backward compatible)

**✨ New Features:**
- **Function Parameters**: Full extraction with names and TypeScript types
- **Return Types**: TypeScript return type annotations
- **Class Methods**: Complete method extraction with signatures, visibility, and async flags
- **Export Default**: Proper detection of `export default` statements
- **Decorators**: Support for TypeScript and Python decorators
- **JSDoc/TSDoc**: Documentation comment extraction
- **Async Detection**: Automatic identification of async functions and methods

---

### Areas for Contribution

#### MCP Improvements

| # | Tool | Improvement |
|---|------|-------------|
| 1 | `get_callers` | Add `recursive: true` param for call chain |
| 2 | `get_complexity` | Add maintainability index |
| 3 | `search_code` | New tool for grep with context |
| 4 | `get_dependencies` | Visualize dependency tree of a file |

#### Refactoring

| File | Complexity | Action |
|------|------------|--------|
| `symbols.rs` | 382 | Split into modules (`js.rs`, `rust.rs`, `python.rs`, `astro.rs`) |
| `analyzer.rs` | 73 | Extract `process_import` logic |
| `handlers.ts` | - | Factor out error handling |

### New Language Support

Want to add support for a new language? Here's what you need:

1. Add tree-sitter grammar to `analyzer/Cargo.toml`
2. Create extraction functions in `analyzer/src/symbols.rs`
3. Add import parsing in `analyzer/src/parser.rs`
4. Add tests in `analyzer/tests/`

Languages we'd love to support:
- Go
- Java
- C/C++
- Ruby
- PHP

---

## Project Structure

```
codeast/
├── analyzer/          # Rust - Core analysis engine
│   ├── src/
│   │   ├── main.rs        # CLI entry point
│   │   ├── analyzer.rs    # Orchestration
│   │   ├── symbols.rs     # AST symbol extraction
│   │   ├── parser.rs      # Import extraction
│   │   ├── complexity.rs  # Metrics calculation
│   │   ├── duplicates.rs  # Duplicate detection
│   │   └── graph.rs       # Dependency graph
│   └── Cargo.toml
│
├── mcp/               # TypeScript - MCP server wrapper
│   ├── src/
│   │   ├── mcp/
│   │   │   ├── server.ts      # MCP entry point
│   │   │   ├── tools.ts       # Tool definitions
│   │   │   └── handlers.ts    # Tool implementations
│   │   └── services/
│   │       ├── analyzer.ts    # Process management
│   │       └── queries.ts     # Query API
│   └── package.json
│
└── docs/              # Landing page
```

## License

MIT

---

**Found a bug? Have an idea?** Open an issue or submit a PR!
