/**
 * Targeted query service for MCP tools
 * Returns minimal, focused responses instead of full graph dumps
 * Live mode only - real-time analysis via Rust analyzer
 */

import { AnalysisGraph, FunctionSymbol, ComplexityMetrics, DuplicateBlock, analyzeProject, analyzeFile, AnalyzeFileResult } from './analyzer.js';
import { join, isAbsolute } from 'path';

// ============ Types ============

/**
 * Options for all query functions
 * projectPath is required for all queries
 */
export interface QueryOptions {
  projectPath: string;
  limit?: number;
  offset?: number;
}

export interface CallerInfo {
  file: string;
  line: number;
  function: string;
}

export interface ImportsResult {
  internal: string[];
  external: string[];
}

export interface ComplexityResult {
  cyclomatic: number;
  cognitive: number;
  nesting: number;
  loc: number;
}

export interface CyclesResult {
  cycles: string[][];
  count: number;
}

export interface DuplicateResult {
  file1: string;
  file2: string;
  similarity: number;
  lines: number;
}

export interface DuplicatesResult {
  duplicates: DuplicateResult[];
  ratio: number;
  total?: number;
  hasMore?: boolean;
}

export interface SymbolInfo {
  name: string;
  line: number;
  exported: boolean;
}

export interface SymbolsResult {
  functions: SymbolInfo[];
  classes: SymbolInfo[];
  types: SymbolInfo[];
}

export interface FileInfoResult {
  path: string;
  type: string;
  imports: number;
  importedBy: number;
  avgComplexity: number | null;
}

// ============ Core Functions ============

/**
 * Analyze a project in real-time
 */
async function getGraph(projectPath: string): Promise<AnalysisGraph> {
  return await analyzeProject(projectPath, {
    symbols: true,
    detectCycles: true,
    metrics: true,
    calls: true,
    duplicates: true
  });
}

/**
 * Get single file analysis (FAST - ~50ms instead of 30s)
 * Use this when you only need info about one specific file
 */
async function getSingleFileAnalysis(
  file: string,
  projectPath: string,
  options: { symbols?: boolean; metrics?: boolean; calls?: boolean } = {}
): Promise<AnalyzeFileResult | null> {
  try {
    // Build absolute path
    const filePath = isAbsolute(file) ? file : join(projectPath, file);
    return await analyzeFile(filePath, options);
  } catch (error) {
    console.error(`Single file analysis failed for ${file}:`, error);
    return null;
  }
}

/**
 * Normalize file path for comparison
 */
function normalizePath(file: string): string {
  return file
    .replace(/^\.\//, '')
    .replace(/\\/g, '/')
    .toLowerCase();
}

/**
 * Check if a path matches (with flexible matching)
 */
function pathMatches(nodePath: string, searchPath: string): boolean {
  const normalizedNode = normalizePath(nodePath);
  const normalizedSearch = normalizePath(searchPath);

  // Exact match
  if (normalizedNode === normalizedSearch) return true;

  // Ends with match (for partial paths)
  if (normalizedNode.endsWith(normalizedSearch)) return true;
  if (normalizedSearch.endsWith(normalizedNode)) return true;

  return false;
}

/**
 * Find a node by file path
 */
function findNode(graph: AnalysisGraph, file: string) {
  return graph.nodes.find(n => pathMatches(n.id, file));
}

// ============ Query Functions ============

/**
 * Get files that import a given file
 */
export async function queryImportedBy(file: string, options: QueryOptions): Promise<string[]> {
  const graph = await getGraph(options.projectPath);

  const results: string[] = [];
  for (const edge of graph.edges) {
    if (pathMatches(edge.to, file)) {
      results.push(edge.from);
    }
  }

  return [...new Set(results)]; // Deduplicate
}

/**
 * Get imports of a file (internal vs external)
 * Uses FAST single-file analysis
 */
export async function queryImports(file: string, options: QueryOptions): Promise<ImportsResult> {
  // FAST PATH: Use single-file analysis
  const result = await getSingleFileAnalysis(file, options.projectPath);
  if (result) {
    const internal: string[] = [];
    const external: string[] = [];

    for (const imp of result.imports) {
      if (imp.is_external) {
        external.push(imp.source);
      } else {
        internal.push(imp.source);
      }
    }

    return {
      internal: [...new Set(internal)],
      external: [...new Set(external)]
    };
  }

  // SLOW PATH: Full graph analysis (fallback)
  const graph = await getGraph(options.projectPath);

  const internal: string[] = [];
  const external: string[] = [];

  // Build a set of file node IDs for quick lookup
  const fileNodes = new Set(
    graph.nodes.filter(n => n.type === 'file').map(n => normalizePath(n.id))
  );

  for (const edge of graph.edges) {
    if (pathMatches(edge.from, file)) {
      const targetNode = graph.nodes.find(n => n.id === edge.to);
      if (targetNode) {
        if (targetNode.type === 'external') {
          external.push(edge.to);
        } else if (targetNode.type === 'file') {
          internal.push(edge.to);
        }
      } else if (fileNodes.has(normalizePath(edge.to))) {
        internal.push(edge.to);
      } else {
        external.push(edge.to);
      }
    }
  }

  return {
    internal: [...new Set(internal)],
    external: [...new Set(external)]
  };
}

/**
 * Check if function names match (handles module prefixes)
 * Examples:
 *   matchesFunctionName("push", "Vec::push") -> true
 *   matchesFunctionName("Vec::push", "push") -> true
 *   matchesFunctionName("Vec::push", "Vec::push") -> true
 */
function matchesFunctionName(call: string, searchName: string): boolean {
  // Exact match
  if (call === searchName) return true;

  // Strip module prefix from both and compare base names
  const searchBase = searchName.split('::').pop() || searchName;
  const callBase = call.split('::').pop() || call;

  // Match base names (handles "method" matching "Type::method" or vice versa)
  if (callBase === searchBase) return true;

  // Match with prefix: search "method" should match calls to "Type::method"
  if (call.endsWith(`::${searchName}`)) return true;

  // Match without prefix: search "Type::method" should match calls to "method"
  if (searchName.endsWith(`::${call}`)) return true;

  return false;
}

/**
 * Get functions/locations that call a specific function
 * Supports fuzzy matching with/without module prefixes (e.g., "fn" vs "module::fn")
 */
export async function queryCallers(
  file: string,
  functionName: string,
  options: QueryOptions
): Promise<CallerInfo[]> {
  const graph = await getGraph(options.projectPath);

  const callers: CallerInfo[] = [];

  for (const node of graph.nodes) {
    if (node.type !== 'file' || !node.symbols?.functions) continue;

    for (const func of node.symbols.functions as FunctionSymbol[]) {
      // Check if any of the function's calls match the search name (with fuzzy matching)
      if (func.calls?.some(call => matchesFunctionName(call, functionName))) {
        callers.push({
          file: node.id,
          line: func.line,
          function: func.name
        });
      }
    }
  }

  return callers;
}

/**
 * Get functions called by a specific function
 */
export async function queryCalls(
  file: string,
  functionName: string,
  options: QueryOptions
): Promise<string[]> {
  const graph = await getGraph(options.projectPath);

  const node = findNode(graph, file);
  if (!node?.symbols?.functions) return [];

  const functions = node.symbols.functions as FunctionSymbol[];
  const func = functions.find(f => f.name === functionName);

  return func?.calls || [];
}

/**
 * Get complexity metrics for a file or function
 * Uses FAST single-file analysis
 */
export async function queryComplexity(
  file: string,
  functionName: string | undefined,
  options: QueryOptions
): Promise<ComplexityResult | null> {
  // FAST PATH: Use single-file analysis
  const result = await getSingleFileAnalysis(file, options.projectPath, { metrics: true });
  if (result?.complexity) {
    if (functionName) {
      // Specific function
      const func = result.complexity.functions.find(f => f.name === functionName);
      if (!func) return null;

      return {
        cyclomatic: func.metrics.cyclomatic,
        cognitive: func.metrics.cognitive,
        nesting: func.metrics.max_nesting,
        loc: func.metrics.lines_of_code
      };
    } else {
      // File-level metrics
      return {
        cyclomatic: result.complexity.file_metrics.cyclomatic,
        cognitive: result.complexity.file_metrics.cognitive,
        nesting: result.complexity.file_metrics.max_nesting,
        loc: result.complexity.file_metrics.lines_of_code
      };
    }
  }

  // SLOW PATH: Full graph analysis (fallback)
  const graph = await getGraph(options.projectPath);

  const node = findNode(graph, file);
  if (!node?.symbols?.functions) return null;

  const functions = node.symbols.functions as FunctionSymbol[];

  if (functionName) {
    // Specific function
    const func = functions.find(f => f.name === functionName);
    if (!func?.complexity) return null;

    return {
      cyclomatic: func.complexity.cyclomatic,
      cognitive: func.complexity.cognitive,
      nesting: func.complexity.max_nesting,
      loc: func.complexity.lines_of_code
    };
  } else {
    // Aggregate for file
    const complexities = functions
      .filter(f => f.complexity)
      .map(f => f.complexity!);

    if (complexities.length === 0) return null;

    const sum = (arr: number[]) => arr.reduce((a, b) => a + b, 0);
    const avg = (arr: number[]) => Math.round((sum(arr) / arr.length) * 10) / 10;

    return {
      cyclomatic: avg(complexities.map(c => c.cyclomatic)),
      cognitive: avg(complexities.map(c => c.cognitive)),
      nesting: Math.max(...complexities.map(c => c.max_nesting)),
      loc: sum(complexities.map(c => c.lines_of_code))
    };
  }
}

/**
 * Get dependency cycles (optionally filtered by file)
 */
export async function queryCycles(file: string | undefined, options: QueryOptions): Promise<CyclesResult> {
  const graph = await getGraph(options.projectPath);
  if (!graph?.cycles) return { cycles: [], count: 0 };

  let cycles = graph.cycles.map(c => c.files);

  if (file) {
    cycles = cycles.filter(cycle =>
      cycle.some(f => pathMatches(f, file))
    );
  }

  return {
    cycles,
    count: cycles.length
  };
}

/**
 * Get duplicate code blocks (optionally filtered by file)
 */
export async function queryDuplicates(file: string | undefined, options: QueryOptions): Promise<DuplicatesResult> {
  const graph = await getGraph(options.projectPath);
  if (!graph?.duplicates) return { duplicates: [], ratio: 0, total: 0, hasMore: false };

  let dupes = graph.duplicates.duplicates;

  if (file) {
    dupes = dupes.filter(d =>
      pathMatches(d.file1, file) || pathMatches(d.file2, file)
    );
  }

  const total = dupes.length;
  const limit = options.limit ?? 20; // Default limit: 20
  const offset = options.offset ?? 0;

  // Apply pagination
  const paginatedDupes = dupes.slice(offset, offset + limit);

  return {
    duplicates: paginatedDupes.map(d => ({
      file1: d.file1,
      file2: d.file2,
      similarity: d.similarity,
      lines: d.lines
    })),
    ratio: graph.duplicates.duplication_ratio,
    total,
    hasMore: offset + limit < total
  };
}

/**
 * Get symbols (functions, classes, types) in a file
 * Uses FAST single-file analysis
 */
export async function querySymbols(file: string, options: QueryOptions): Promise<SymbolsResult> {
  // FAST PATH: Use single-file analysis
  const result = await getSingleFileAnalysis(file, options.projectPath, { symbols: true });
  if (result?.symbols) {
    const functions: SymbolInfo[] = [];
    const classes: SymbolInfo[] = [];
    const types: SymbolInfo[] = [];

    if (result.symbols.functions) {
      for (const f of result.symbols.functions) {
        functions.push({
          name: f.name,
          line: f.line,
          exported: f.exported ?? false
        });
      }
    }

    if (result.symbols.classes) {
      for (const c of result.symbols.classes) {
        classes.push({
          name: c.name,
          line: c.line,
          exported: c.exported ?? false
        });
      }
    }

    if (result.symbols.types) {
      for (const t of result.symbols.types) {
        types.push({
          name: t.name,
          line: t.line,
          exported: t.exported ?? false
        });
      }
    }

    return { functions, classes, types };
  }

  // SLOW PATH: Full graph analysis (fallback)
  const graph = await getGraph(options.projectPath);

  const node = findNode(graph, file);
  if (!node?.symbols) return { functions: [], classes: [], types: [] };

  const functions: SymbolInfo[] = [];
  const classes: SymbolInfo[] = [];
  const types: SymbolInfo[] = [];

  // Extract functions
  if (node.symbols.functions) {
    for (const f of node.symbols.functions as FunctionSymbol[]) {
      functions.push({
        name: f.name,
        line: f.line,
        exported: f.exported ?? f.public ?? false
      });
    }
  }

  // Extract classes (if available in symbols)
  if (node.symbols.classes && Array.isArray(node.symbols.classes)) {
    for (const c of node.symbols.classes as any[]) {
      classes.push({
        name: c.name,
        line: c.line,
        exported: c.exported ?? c.public ?? false
      });
    }
  }

  // Extract types (if available in symbols)
  if (node.symbols.types && Array.isArray(node.symbols.types)) {
    for (const t of node.symbols.types as any[]) {
      types.push({
        name: t.name,
        line: t.line,
        exported: t.exported ?? false
      });
    }
  }

  return { functions, classes, types };
}

/**
 * Get summary info about a file
 */
export async function queryFileInfo(file: string, options: QueryOptions): Promise<FileInfoResult | null> {
  const graph = await getGraph(options.projectPath);

  const node = findNode(graph, file);
  if (!node) return null;

  // Count imports (outgoing edges)
  const imports = graph.edges.filter(e => pathMatches(e.from, file)).length;

  // Count importedBy (incoming edges)
  const importedBy = graph.edges.filter(e => pathMatches(e.to, file)).length;

  // Calculate average complexity
  let avgComplexity: number | null = null;
  if (node.symbols?.functions) {
    const functions = node.symbols.functions as FunctionSymbol[];
    const complexities = functions
      .filter(f => f.complexity?.cyclomatic)
      .map(f => f.complexity!.cyclomatic);

    if (complexities.length > 0) {
      avgComplexity = Math.round((complexities.reduce((a, b) => a + b, 0) / complexities.length) * 10) / 10;
    }
  }

  return {
    path: node.id,
    type: node.type,
    imports,
    importedBy,
    avgComplexity
  };
}

/**
 * Search for files matching a pattern
 */
export async function querySearchFiles(pattern: string, options: QueryOptions): Promise<string[]> {
  const graph = await getGraph(options.projectPath);

  // Convert glob pattern to regex
  const regexPattern = pattern
    .replace(/\./g, '\\.')
    .replace(/\*\*/g, '.*')
    .replace(/\*/g, '[^/]*')
    .replace(/\?/g, '.');

  const regex = new RegExp(regexPattern, 'i');

  return graph.nodes
    .filter(n => n.type === 'file' && regex.test(n.id))
    .map(n => n.id);
}
