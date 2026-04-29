import fs from 'node:fs';
import path from 'node:path';
import { DEFAULT_SETTINGS, type SettingsDto, type SettingsPatchDto } from '../dto.js';
import { settingsPath } from '../paths.js';

let cached: SettingsDto | null = null;

export function loadSettings(): SettingsDto {
  if (cached) return cached;
  const file = settingsPath();
  if (!fs.existsSync(file)) {
    cached = { ...DEFAULT_SETTINGS };
    return cached;
  }
  try {
    const raw = fs.readFileSync(file, 'utf8');
    const parsed = JSON.parse(raw) as Partial<SettingsDto>;
    cached = { ...DEFAULT_SETTINGS, ...parsed };
    return cached;
  } catch {
    cached = { ...DEFAULT_SETTINGS };
    return cached;
  }
}

export function saveSettings(settings: SettingsDto): void {
  const file = settingsPath();
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, JSON.stringify(settings, null, 2), 'utf8');
  cached = settings;
}

export function applyPatch(patch: SettingsPatchDto): SettingsDto {
  const next = { ...loadSettings(), ...patch };
  saveSettings(next);
  return next;
}
