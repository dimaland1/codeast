import { spawn, ChildProcess } from 'child_process';
import { ensureBinaryExists } from './binary.js';

const ANALYZER_PORT = 31415;
export const ANALYZER_URL = process.env.ANALYZER_URL || `http://localhost:${ANALYZER_PORT}`;

// ============================================================================
// Analyzer Process Management
// ============================================================================

let analyzerProcess: ChildProcess | null = null;

export async function isAnalyzerHealthy(): Promise<boolean> {
  try {
    const res = await fetch(`${ANALYZER_URL}/health`, {
      signal: AbortSignal.timeout(1000)
    });
    return res.ok;
  } catch {
    return false;
  }
}

async function waitForHealth(timeoutMs: number): Promise<void> {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    if (await isAnalyzerHealthy()) {
      return;
    }
    await new Promise(resolve => setTimeout(resolve, 100));
  }
  throw new Error('Analyzer failed to start within timeout');
}

export async function ensureAnalyzerRunning(): Promise<void> {
  // Already running?
  if (await isAnalyzerHealthy()) {
    return;
  }

  // Find or download binary
  const binaryPath = await ensureBinaryExists();

  console.error(`[codeast] Starting analyzer: ${binaryPath}`);

  // Spawn the process
  analyzerProcess = spawn(binaryPath, ['serve', '--port', String(ANALYZER_PORT)], {
    stdio: ['ignore', 'pipe', 'pipe']
  });

  // Log errors
  analyzerProcess.stderr?.on('data', (data) => {
    console.error(`[analyzer] ${data.toString().trim()}`);
  });

  analyzerProcess.on('error', (err) => {
    console.error(`[codeast] Analyzer error: ${err.message}`);
  });

  analyzerProcess.on('exit', (code) => {
    if (code !== 0 && code !== null) {
      console.error(`[codeast] Analyzer exited with code ${code}`);
    }
    analyzerProcess = null;
  });

  // Wait for health
  await waitForHealth(5000);
  console.error('[codeast] Analyzer ready');
}

export function stopAnalyzer(): void {
  if (analyzerProcess) {
    console.error('[codeast] Stopping analyzer');
    analyzerProcess.kill();
    analyzerProcess = null;
  }
}

// ============================================================================
// Types
// ============================================================================

export interface AnalyzeOptions {
  symbols?: boolean;
  detectCycles?: boolean;
  metrics?: boolean;
  calls?: boolean;
  duplicates?: boolean;
}

export interface DuplicateBlock {
  file1: string;
  file2: string;
  line1: number;
  line2: number;
  name1: string;
  name2: string;
  lines: number;
  similarity: number;
}

export interface DuplicateReport {
  duplicates: DuplicateBlock[];
  total_duplicated_lines: number;
  duplication_ratio: number;
}

export interface ComplexityMetrics {
  cyclomatic: number;
  cognitive: number;
  max_nesting: number;
  lines_of_code: number;
}

export interface FunctionSymbol {
  name: string;
  line: number;
  exported?: boolean;
  public?: boolean;
  calls?: string[];
  complexity?: ComplexityMetrics;
}

export interface AnalysisGraph {
  nodes: Array<{ id: string; type: string; symbols?: { functions?: FunctionSymbol[]; [key: string]: unknown } }>;
  edges: Array<{ from: string; to: string; kind: string }>;
  cycles?: Array<{ files: string[]; length: number }>;
  metadata?: { has_cycles: boolean; cycle_count: number };
  duplicates?: DuplicateReport;
}

export interface AnalyzerError {
  error: string;
}

export async function analyzeProject(
  path: string,
  options: AnalyzeOptions = {}
): Promise<AnalysisGraph> {
  const {
    symbols = false,
    detectCycles = true,
    metrics = false,
    calls = false,
    duplicates = false
  } = options;

  let response: Response;
  try {
    response = await fetch(`${ANALYZER_URL}/analyze`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        path,
        symbols,
        detect_cycles: detectCycles,
        metrics,
        calls,
        duplicates
      })
    });
  } catch (error) {
    throw new AnalyzerServiceError('Analyzer service unavailable');
  }

  const data = await response.json();

  if (!response.ok) {
    const errorData = data as AnalyzerError;
    throw new AnalyzerRequestError(errorData.error || 'Analysis failed', response.status);
  }

  return data as AnalysisGraph;
}

export class AnalyzerServiceError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'AnalyzerServiceError';
  }
}

export class AnalyzerRequestError extends Error {
  statusCode: number;

  constructor(message: string, statusCode: number) {
    super(message);
    this.name = 'AnalyzerRequestError';
    this.statusCode = statusCode;
  }
}

// ============================================================================
// Single File Analysis (Fast)
// ============================================================================

export interface AnalyzeFileOptions {
  symbols?: boolean;
  metrics?: boolean;
  calls?: boolean;
}

export interface FileImport {
  source: string;
  is_external: boolean;
  line: number;
}

export interface AnalyzeFileResult {
  file: string;
  imports: FileImport[];
  symbols?: {
    functions?: FunctionSymbol[];
    classes?: Array<{ name: string; line: number; exported?: boolean }>;
    types?: Array<{ name: string; line: number; exported?: boolean }>;
  };
  complexity?: {
    functions: Array<{ name: string; line: number; metrics: ComplexityMetrics }>;
    file_metrics: ComplexityMetrics;
  };
}

export async function analyzeFile(
  filePath: string,
  options: AnalyzeFileOptions = {}
): Promise<AnalyzeFileResult> {
  const {
    symbols = false,
    metrics = false,
    calls = false
  } = options;

  let response: Response;
  try {
    response = await fetch(`${ANALYZER_URL}/analyze-file`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        file: filePath,
        symbols,
        metrics,
        calls
      })
    });
  } catch (error) {
    throw new AnalyzerServiceError('Analyzer service unavailable');
  }

  const data = await response.json();

  if (!response.ok) {
    const errorData = data as AnalyzerError;
    throw new AnalyzerRequestError(errorData.error || 'File analysis failed', response.status);
  }

  return data as AnalyzeFileResult;
}
