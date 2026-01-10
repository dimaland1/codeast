import { createWriteStream, existsSync, mkdirSync, chmodSync } from 'fs';
import { join, dirname } from 'path';
import { Readable } from 'stream';
import { finished } from 'stream/promises';
import { fileURLToPath } from 'url';
import os from 'os';

const __filename = fileURLToPath(import.meta.url);
const __dirname = dirname(__filename);

const GITHUB_REPO = 'dimaland1/codeast';
const BINARY_NAME = 'codebase-analysis';

interface PlatformInfo {
  os: 'windows' | 'linux' | 'darwin';
  arch: 'x64' | 'arm64';
  ext: string;
}

function getPlatformInfo(): PlatformInfo {
  const platform = process.platform;
  const arch = process.arch;

  return {
    os: platform === 'win32' ? 'windows' : platform === 'darwin' ? 'darwin' : 'linux',
    arch: arch === 'arm64' ? 'arm64' : 'x64',
    ext: platform === 'win32' ? '.exe' : ''
  };
}

export function getBinaryDir(): string {
  return join(os.homedir(), '.codeast', 'bin');
}

export function getBinaryPath(): string {
  const { ext } = getPlatformInfo();
  return join(getBinaryDir(), `${BINARY_NAME}${ext}`);
}

export function getDevBinaryPath(): string {
  const { ext } = getPlatformInfo();
  // From mcp/dist/services/ -> analyzer/target/release/
  const devPath = join(__dirname, '..', '..', '..', '..', 'analyzer', 'target', 'release', `${BINARY_NAME}${ext}`);
  return devPath;
}

export function findBinaryPath(): string | null {
  // 1. Check dev path first (local build)
  const devPath = getDevBinaryPath();
  if (existsSync(devPath)) {
    console.error('[codeast] Using local dev binary');
    return devPath;
  }

  // 2. Check production path
  const prodPath = getBinaryPath();
  if (existsSync(prodPath)) {
    return prodPath;
  }

  return null;
}

export async function downloadBinary(): Promise<string> {
  const binDir = getBinaryDir();
  const { os: osName, arch, ext } = getPlatformInfo();
  const binaryPath = join(binDir, `${BINARY_NAME}${ext}`);

  // Create directory
  mkdirSync(binDir, { recursive: true });

  // Download from GitHub Releases
  const assetName = `${BINARY_NAME}-${osName}-${arch}${ext}`;
  const url = `https://github.com/${GITHUB_REPO}/releases/latest/download/${assetName}`;

  console.error(`[codeast] Downloading analyzer from ${url}...`);

  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`Failed to download analyzer: ${response.status} ${response.statusText}`);
  }

  if (!response.body) {
    throw new Error('No response body');
  }

  // Write to file
  const fileStream = createWriteStream(binaryPath);
  await finished(Readable.fromWeb(response.body as any).pipe(fileStream));

  // Make executable (Unix)
  if (process.platform !== 'win32') {
    chmodSync(binaryPath, 0o755);
  }

  console.error('[codeast] Analyzer downloaded successfully');
  return binaryPath;
}

export async function ensureBinaryExists(): Promise<string> {
  // Check if binary already exists
  const existingPath = findBinaryPath();
  if (existingPath) {
    return existingPath;
  }

  // Download it
  return await downloadBinary();
}
