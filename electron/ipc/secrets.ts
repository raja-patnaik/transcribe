import { safeStorage } from 'electron';
import fs from 'node:fs';
import path from 'node:path';
import { configDir } from '../paths.js';

const FILE = 'azure-credentials.bin';

interface AzureCredentials {
  key: string;
  region: string;
}

function credPath(): string {
  return path.join(configDir(), FILE);
}

export function setAzureCredentials(key: string, region: string): void {
  if (!safeStorage.isEncryptionAvailable()) {
    throw new Error('OS-level credential encryption is not available on this platform');
  }
  const payload: AzureCredentials = { key, region };
  const cipher = safeStorage.encryptString(JSON.stringify(payload));
  fs.mkdirSync(path.dirname(credPath()), { recursive: true });
  fs.writeFileSync(credPath(), cipher);
}

export function getAzureCredentials(): AzureCredentials | null {
  const file = credPath();
  if (!fs.existsSync(file)) return null;
  if (!safeStorage.isEncryptionAvailable()) return null;
  try {
    const cipher = fs.readFileSync(file);
    const json = safeStorage.decryptString(cipher);
    return JSON.parse(json) as AzureCredentials;
  } catch {
    return null;
  }
}

export function hasAzureCredentials(): boolean {
  const c = getAzureCredentials();
  return !!c && !!c.key && !!c.region;
}

export function clearAzureCredentials(): void {
  const file = credPath();
  if (fs.existsSync(file)) fs.unlinkSync(file);
}
