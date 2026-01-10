import { ANALYZER_URL } from '../services/analyzer.js';
import {
  queryImportedBy,
  queryImports,
  queryCallers,
  queryCalls,
  queryComplexity,
  queryCycles,
  queryDuplicates,
  querySymbols,
  queryFileInfo,
  querySearchFiles,
  QueryOptions
} from '../services/queries.js';
import { CallToolResult } from '@modelcontextprotocol/sdk/types.js';
import { resolve, isAbsolute } from 'path';

// ============ Path Resolution ============

/**
 * Resolve a path to absolute, with validation
 * Returns { path, warning? } or { error }
 */
function resolvePath(inputPath: string): { path: string; warning?: string } | { error: string } {
  // Already absolute
  if (isAbsolute(inputPath)) {
    return { path: inputPath };
  }

  // Resolve relative path from CWD
  const resolved = resolve(inputPath);

  // Check if it's trying to analyze the MCP server itself
  if (resolved.includes('codebase-analysis') && (
    resolved.includes('middleware') ||
    resolved.includes('analyzer') && resolved.includes('src')
  )) {
    return {
      error: `Cannot analyze the MCP server itself. The path "${inputPath}" resolved to "${resolved}". Please provide an absolute path to your target project.`
    };
  }

  // Warn about relative paths
  const warning = `Relative path "${inputPath}" resolved to "${resolved}". For clarity, consider using absolute paths.`;

  return { path: resolved, warning };
}

/**
 * Resolve projectPath for query options
 */
function resolveProjectPath(projectPath: string): { path: string; warning?: string } | { error: string } {
  const result = resolvePath(projectPath);
  if ('error' in result) return result;

  return { path: result.path, warning: result.warning };
}

function textResult(text: string, isError = false): CallToolResult {
  return {
    content: [{ type: 'text', text }],
    isError
  };
}

function jsonResult(data: any): CallToolResult {
  return textResult(JSON.stringify(data, null, 2));
}

async function handleStatus(): Promise<CallToolResult> {
  // Check analyzer health
  let analyzerStatus: 'up' | 'down' = 'down';
  try {
    const res = await fetch(`${ANALYZER_URL}/health`, {
      signal: AbortSignal.timeout(2000)
    });
    if (res.ok) analyzerStatus = 'up';
  } catch {
    // Analyzer is down
  }

  return jsonResult({
    analyzer: {
      status: analyzerStatus,
      url: ANALYZER_URL
    },
    ready: analyzerStatus === 'up',
    hint: analyzerStatus === 'up'
      ? 'Ready! Use get_imports, get_symbols, etc. with projectPath parameter.'
      : 'Analyzer is down. Start it with: cd analyzer && cargo run -- serve --port 31415'
  });
}

export async function handleToolCall(
  name: string,
  args: Record<string, unknown>
): Promise<CallToolResult> {
  try {
    switch (name) {
      case 'status':
        return await handleStatus();
      case 'run_tests':
        return await handleRunTests(args);

      // Targeted query tools (live analysis)
      case 'get_imported_by':
        return await handleGetImportedBy(args);
      case 'get_imports':
        return await handleGetImports(args);
      case 'get_callers':
        return await handleGetCallers(args);
      case 'get_calls':
        return await handleGetCalls(args);
      case 'get_complexity':
        return await handleGetComplexity(args);
      case 'get_cycles':
        return await handleGetCycles(args);
      case 'get_duplicates':
        return await handleGetDuplicates(args);
      case 'get_symbols':
        return await handleGetSymbols(args);
      case 'get_file_info':
        return await handleGetFileInfo(args);
      case 'search_files':
        return await handleSearchFiles(args);

      default:
        return textResult(`Unknown tool: ${name}`, true);
    }
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    return textResult(`Error: ${message}`, true);
  }
}

async function handleRunTests(args: Record<string, unknown>): Promise<CallToolResult> {
  const projectPath = args.path as string;
  if (!projectPath) {
    return textResult('Error: path is required', true);
  }

  const customCommand = args.command as string | undefined;
  const timeout = ((args.timeout as number) ?? 120) * 1000; // Convert to ms

  const { exec } = await import('child_process');
  const { promisify } = await import('util');
  const { existsSync } = await import('fs');
  const path = await import('path');

  const execAsync = promisify(exec);

  // Detect project type and determine test command
  let testCommand: string;

  if (customCommand) {
    testCommand = customCommand;
  } else {
    const hasPackageJson = existsSync(path.join(projectPath, 'package.json'));
    const hasCargoToml = existsSync(path.join(projectPath, 'Cargo.toml'));
    const hasPytest = existsSync(path.join(projectPath, 'pytest.ini')) ||
                      existsSync(path.join(projectPath, 'pyproject.toml')) ||
                      existsSync(path.join(projectPath, 'setup.py'));

    if (hasCargoToml) {
      testCommand = 'cargo test';
    } else if (hasPackageJson) {
      testCommand = 'npm test';
    } else if (hasPytest) {
      testCommand = 'pytest';
    } else {
      return textResult('Error: Could not detect project type. Use "command" parameter to specify test command.', true);
    }
  }

  try {
    const startTime = Date.now();
    const { stdout, stderr } = await execAsync(testCommand, {
      cwd: projectPath,
      timeout,
      maxBuffer: 10 * 1024 * 1024 // 10MB
    });
    const duration = ((Date.now() - startTime) / 1000).toFixed(2);

    return jsonResult({
      success: true,
      command: testCommand,
      duration: `${duration}s`,
      stdout: stdout.trim(),
      stderr: stderr.trim() || undefined
    });

  } catch (error: any) {
    const duration = error.killed ? 'timeout' : 'failed';

    return jsonResult({
      success: false,
      command: testCommand,
      duration,
      exitCode: error.code,
      stdout: error.stdout?.trim() || '',
      stderr: error.stderr?.trim() || error.message
    });
  }
}

// ============ Targeted Query Handlers ============
// All handlers use live mode (real-time analysis)
// projectPath is required for all queries

/**
 * Helper to build QueryOptions from args
 * Requires projectPath
 */
function buildQueryOptions(args: Record<string, unknown>): QueryOptions | { error: string } {
  const inputProjectPath = args.projectPath as string | undefined;

  if (!inputProjectPath) {
    return { error: 'projectPath is required' };
  }

  // Resolve and validate projectPath
  const resolved = resolveProjectPath(inputProjectPath);
  if ('error' in resolved) {
    return { error: resolved.error };
  }

  return {
    projectPath: resolved.path
  };
}

async function handleGetImportedBy(args: Record<string, unknown>): Promise<CallToolResult> {
  const file = args.file as string;
  if (!file) {
    return textResult('Error: file is required', true);
  }

  const options = buildQueryOptions(args);
  if ('error' in options) {
    return textResult(`Error: ${options.error}`, true);
  }

  const files = await queryImportedBy(file, options);
  return jsonResult({ files });
}

async function handleGetImports(args: Record<string, unknown>): Promise<CallToolResult> {
  const file = args.file as string;
  if (!file) {
    return textResult('Error: file is required', true);
  }

  const options = buildQueryOptions(args);
  if ('error' in options) {
    return textResult(`Error: ${options.error}`, true);
  }

  const result = await queryImports(file, options);
  return jsonResult(result);
}

async function handleGetCallers(args: Record<string, unknown>): Promise<CallToolResult> {
  const file = args.file as string;
  const functionName = args.functionName as string;

  if (!file) {
    return textResult('Error: file is required', true);
  }
  if (!functionName) {
    return textResult('Error: functionName is required', true);
  }

  const options = buildQueryOptions(args);
  if ('error' in options) {
    return textResult(`Error: ${options.error}`, true);
  }

  const callers = await queryCallers(file, functionName, options);
  return jsonResult({ callers });
}

async function handleGetCalls(args: Record<string, unknown>): Promise<CallToolResult> {
  const file = args.file as string;
  const functionName = args.functionName as string;

  if (!file) {
    return textResult('Error: file is required', true);
  }
  if (!functionName) {
    return textResult('Error: functionName is required', true);
  }

  const options = buildQueryOptions(args);
  if ('error' in options) {
    return textResult(`Error: ${options.error}`, true);
  }

  const calls = await queryCalls(file, functionName, options);
  return jsonResult({ calls });
}

async function handleGetComplexity(args: Record<string, unknown>): Promise<CallToolResult> {
  const file = args.file as string;
  if (!file) {
    return textResult('Error: file is required', true);
  }

  const functionName = args.functionName as string | undefined;
  const options = buildQueryOptions(args);
  if ('error' in options) {
    return textResult(`Error: ${options.error}`, true);
  }

  const result = await queryComplexity(file, functionName, options);
  if (!result) {
    return textResult(`No complexity data found for ${file}${functionName ? `:${functionName}` : ''}`, true);
  }

  return jsonResult(result);
}

async function handleGetCycles(args: Record<string, unknown>): Promise<CallToolResult> {
  const file = args.file as string | undefined;
  const options = buildQueryOptions(args);
  if ('error' in options) {
    return textResult(`Error: ${options.error}`, true);
  }

  const result = await queryCycles(file, options);
  return jsonResult(result);
}

async function handleGetDuplicates(args: Record<string, unknown>): Promise<CallToolResult> {
  const file = args.file as string | undefined;
  const options = buildQueryOptions(args);
  if ('error' in options) {
    return textResult(`Error: ${options.error}`, true);
  }

  // Add pagination support
  options.limit = (args.limit as number) ?? 20;
  options.offset = (args.offset as number) ?? 0;

  const result = await queryDuplicates(file, options);
  return jsonResult({
    ...result,
    pagination: {
      limit: options.limit,
      offset: options.offset,
      returned: result.duplicates.length
    }
  });
}

async function handleGetSymbols(args: Record<string, unknown>): Promise<CallToolResult> {
  const file = args.file as string;
  if (!file) {
    return textResult('Error: file is required', true);
  }

  const options = buildQueryOptions(args);
  if ('error' in options) {
    return textResult(`Error: ${options.error}`, true);
  }

  const result = await querySymbols(file, options);
  return jsonResult(result);
}

async function handleGetFileInfo(args: Record<string, unknown>): Promise<CallToolResult> {
  const file = args.file as string;
  if (!file) {
    return textResult('Error: file is required', true);
  }

  const options = buildQueryOptions(args);
  if ('error' in options) {
    return textResult(`Error: ${options.error}`, true);
  }

  const result = await queryFileInfo(file, options);
  if (!result) {
    return textResult(`File not found: ${file}`, true);
  }

  return jsonResult(result);
}

async function handleSearchFiles(args: Record<string, unknown>): Promise<CallToolResult> {
  const pattern = args.pattern as string;
  if (!pattern) {
    return textResult('Error: pattern is required', true);
  }

  const options = buildQueryOptions(args);
  if ('error' in options) {
    return textResult(`Error: ${options.error}`, true);
  }

  const limit = (args.limit as number) ?? 50;
  const allFiles = await querySearchFiles(pattern, options);
  const files = allFiles.slice(0, limit);

  return jsonResult({
    files,
    total: allFiles.length,
    truncated: allFiles.length > limit
  });
}
