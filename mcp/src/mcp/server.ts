#!/usr/bin/env node
import { Server } from '@modelcontextprotocol/sdk/server/index.js';
import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import {
  CallToolRequestSchema,
  ListToolsRequestSchema,
} from '@modelcontextprotocol/sdk/types.js';
import { tools } from './tools.js';
import { handleToolCall } from './handlers.js';
import { ensureAnalyzerRunning, stopAnalyzer } from '../services/analyzer.js';

const server = new Server(
  {
    name: 'codebase-analysis',
    version: '1.0.0',
  },
  {
    capabilities: {
      tools: {},
    },
  }
);

// Handle list_tools request
server.setRequestHandler(ListToolsRequestSchema, async () => {
  return { tools };
});

// Handle call_tool request
server.setRequestHandler(CallToolRequestSchema, async (request) => {
  const { name, arguments: args } = request.params;
  const result = await handleToolCall(name, args ?? {});
  return result;
});

// Cleanup on exit
function cleanup() {
  stopAnalyzer();
  process.exit(0);
}

process.on('SIGINT', cleanup);
process.on('SIGTERM', cleanup);

// Start server
async function main() {
  // Start analyzer first
  await ensureAnalyzerRunning();

  const transport = new StdioServerTransport();
  await server.connect(transport);
  console.error('MCP Server started (codebase-analysis)');
}

main().catch((error) => {
  console.error('Fatal error:', error);
  stopAnalyzer();
  process.exit(1);
});
