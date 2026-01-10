import { Tool } from '@modelcontextprotocol/sdk/types.js';

/**
 * =============================================================================
 * CODEBASE ANALYSIS MCP - Context Window Optimizer
 * =============================================================================
 *
 * PURPOSE: Reduce context window usage by 10-50x.
 *
 * These tools return STRUCTURED DATA instead of raw file contents.
 * The AI gets the SAME information but uses FAR LESS context.
 *
 * USE IN ALL SCENARIOS:
 * - Answering user questions about the codebase
 * - Exploring a file before modifying it
 * - Finding dependencies before refactoring
 * - Understanding architecture during autonomous work
 * - Any time you would Read/Grep/Glob for codebase info
 *
 * COMPARISON:
 *   Read(file.ts)         → 500 lines, 2000 tokens
 *   get_symbols(file.ts)  → [{name, line}], 50 tokens
 *   = SAME INFO, 40x LESS CONTEXT
 *
 *   Grep("functionName")  → 50 matches, 1500 tokens
 *   get_callers(fn)       → [{file, line}], 80 tokens
 *   = SAME INFO, 20x LESS CONTEXT
 *
 * WHY IT MATTERS:
 * - Context window fills up fast on large codebases
 * - Long conversations hit limits
 * - Less context = faster + cheaper responses
 *
 * ALWAYS prefer these tools over Read/Grep when exploring code.
 * =============================================================================
 */

export const tools: Tool[] = [
  {
    name: 'status',
    description: `CALL FIRST: Before any other tool if unsure if analyzer is running.
RETURNS: { analyzer: { status: "up"|"down" }, ready: boolean }`,
    inputSchema: {
      type: 'object',
      properties: {}
    }
  },
  {
    name: 'run_tests',
    description: `Run tests for a project. Auto-detects project type (npm, cargo, python).
RETURNS: { success: boolean, output: string, command: string }`,
    inputSchema: {
      type: 'object',
      properties: {
        path: {
          type: 'string',
          description: 'Path to the project directory'
        },
        command: {
          type: 'string',
          description: 'Custom test command (overrides auto-detection)'
        },
        timeout: {
          type: 'number',
          description: 'Timeout in seconds. Default: 120'
        }
      },
      required: ['path']
    }
  },

  // ============ Code Analysis Tools ============

  {
    name: 'get_callers',
    description: `CONTEXT SAVER: Use this instead of Grep+Read to save 20x tokens during exploration or refactoring.
USE BEFORE: Any refactoring, renaming, or deleting a function.
TRIGGER WORDS: "rename", "refactor", "delete", "change signature", "who uses", "who calls"
REPLACES: grep + read multiple files (saves 10x context tokens)
RETURNS: { callers: [{file, line, function}] } - compact list, not raw code
EXAMPLE: Before renaming "calculateTotal" -> get_callers first`,
    inputSchema: {
      type: 'object',
      properties: {
        file: {
          type: 'string',
          description: 'Path to the file containing the function'
        },
        functionName: {
          type: 'string',
          description: 'Name of the function to find callers for'
        },
        projectPath: {
          type: 'string',
          description: 'Absolute path to the project directory'
        }
      },
      required: ['file', 'functionName', 'projectPath']
    }
  },
  {
    name: 'get_imported_by',
    description: `CONTEXT SAVER: Use this instead of Grep to save 10x tokens when checking file dependencies.
USE BEFORE: Modifying, moving, or deleting any file.
ANSWERS: "What breaks if I change this file?"
REPLACES: grep for import statements (saves 5x context tokens)
RETURNS: { files: ["src/app.ts", "src/index.ts"] } - simple file list, not grep output`,
    inputSchema: {
      type: 'object',
      properties: {
        file: {
          type: 'string',
          description: 'Path to the file (e.g., "src/utils.ts")'
        },
        projectPath: {
          type: 'string',
          description: 'Absolute path to the project directory'
        }
      },
      required: ['file', 'projectPath']
    }
  },
  {
    name: 'get_imports',
    description: `CONTEXT SAVER: Use this instead of reading file headers to save 5x tokens.
USE BEFORE: Understanding what a file depends on.
ANSWERS: "Can I move this file? What does it need?"
RETURNS: { internal: ["./utils"], external: ["react"] } - compact`,
    inputSchema: {
      type: 'object',
      properties: {
        file: {
          type: 'string',
          description: 'Path to the file (e.g., "src/main.ts")'
        },
        projectPath: {
          type: 'string',
          description: 'Absolute path to the project directory'
        }
      },
      required: ['file', 'projectPath']
    }
  },
  {
    name: 'get_symbols',
    description: `CONTEXT SAVER: Use this instead of Read to save 20x tokens when exploring file structure.
USE INSTEAD OF: Reading a large file to understand its structure.
ANSWERS: "What functions/classes are in this file?"
SAVES: 20x tokens vs reading the whole file
RETURNS: { functions: [{name, line, exported}], classes: [...], types: [...] }`,
    inputSchema: {
      type: 'object',
      properties: {
        file: {
          type: 'string',
          description: 'Path to the file (e.g., "src/utils.ts")'
        },
        projectPath: {
          type: 'string',
          description: 'Absolute path to the project directory'
        }
      },
      required: ['file', 'projectPath']
    }
  },
  {
    name: 'get_calls',
    description: `CONTEXT SAVER: Use this instead of reading function body to save 10x tokens.
USE WHEN: Understanding what a function does internally, tracing execution.
ANSWERS: "What does this function call?", "What's the execution flow?"
RETURNS: { calls: ["fetchData", "processResult", "logger.info"] }`,
    inputSchema: {
      type: 'object',
      properties: {
        file: {
          type: 'string',
          description: 'Path to the file containing the function'
        },
        functionName: {
          type: 'string',
          description: 'Name of the function to analyze'
        },
        projectPath: {
          type: 'string',
          description: 'Absolute path to the project directory'
        }
      },
      required: ['file', 'functionName', 'projectPath']
    }
  },
  {
    name: 'get_complexity',
    description: `CONTEXT SAVER: Get complexity metrics without reading the entire file.
USE WHEN: User mentions "refactor", "messy", "complex", "clean up", "simplify". Or when deciding if code needs refactoring.
ANSWERS: "Is this file/function too complex?"
THRESHOLD: cognitive > 30 = needs refactoring
RETURNS: { cyclomatic, cognitive, nesting, loc } - 4 numbers`,
    inputSchema: {
      type: 'object',
      properties: {
        file: {
          type: 'string',
          description: 'Path to the file'
        },
        functionName: {
          type: 'string',
          description: 'Optional: specific function. If omitted, returns file-level metrics.'
        },
        projectPath: {
          type: 'string',
          description: 'Absolute path to the project directory'
        }
      },
      required: ['file', 'projectPath']
    }
  },
  {
    name: 'get_file_info',
    description: `CONTEXT SAVER: Quick file overview without reading it. Use before deciding to Read a file.
USE AS: Quick triage before deciding to read a file.
ANSWERS: "Is this file important? How connected is it?"
RETURNS: { imports, importedBy, avgComplexity } - 3 values`,
    inputSchema: {
      type: 'object',
      properties: {
        file: {
          type: 'string',
          description: 'Path to the file'
        },
        projectPath: {
          type: 'string',
          description: 'Absolute path to the project directory'
        }
      },
      required: ['file', 'projectPath']
    }
  },
  {
    name: 'get_cycles',
    description: `CONTEXT SAVER: Detect circular deps without manually tracing imports across files.
USE WHEN: Import errors, circular dependency issues, architecture review.
ANSWERS: "Are there circular dependencies?"
RETURNS: { cycles: [["a.ts", "b.ts", "a.ts"]], count } - list or empty array`,
    inputSchema: {
      type: 'object',
      properties: {
        file: {
          type: 'string',
          description: 'Optional: filter cycles involving this file'
        },
        projectPath: {
          type: 'string',
          description: 'Absolute path to the project directory'
        }
      },
      required: ['projectPath']
    }
  },
  {
    name: 'get_duplicates',
    description: `CONTEXT SAVER: Find duplicate code without reading and comparing files manually.
USE WHEN: User mentions "DRY", "duplicated", "copy-paste", "refactor". Or when looking for refactoring opportunities.
ANSWERS: "Is there duplicated code to consolidate?"
RETURNS: { duplicates: [{file1, file2, similarity, lines}] }`,
    inputSchema: {
      type: 'object',
      properties: {
        file: {
          type: 'string',
          description: 'Optional: filter duplicates involving this file'
        },
        limit: {
          type: 'number',
          description: 'Max results. Default: 20'
        },
        projectPath: {
          type: 'string',
          description: 'Absolute path to the project directory'
        }
      },
      required: ['projectPath']
    }
  },
  {
    name: 'search_files',
    description: `CONTEXT SAVER: Compact file list instead of verbose glob output.
USE INSTEAD OF: glob or find commands.
RETURNS: { files: [...], total, truncated } - compact file list
SAVES: Cleaner output than glob tool`,
    inputSchema: {
      type: 'object',
      properties: {
        pattern: {
          type: 'string',
          description: 'Glob pattern (e.g., "**/*.test.ts", "**/api/**")'
        },
        limit: {
          type: 'number',
          description: 'Max results. Default: 50'
        },
        projectPath: {
          type: 'string',
          description: 'Absolute path to the project directory'
        }
      },
      required: ['pattern', 'projectPath']
    }
  }
];
