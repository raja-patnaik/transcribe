import { app } from 'electron';
import path from 'node:path';

export const APP_NAME = 'MeetingTranscribe';

export function dataDir(): string {
  return path.join(app.getPath('appData'), APP_NAME);
}

export function configDir(): string {
  return path.join(app.getPath('appData'), APP_NAME);
}

export function logsDir(): string {
  return path.join(app.getPath('logs'));
}

export function settingsPath(): string {
  return path.join(configDir(), 'settings.json');
}

export function dbPath(): string {
  return path.join(dataDir(), 'transcribe.sqlite');
}

export function exportsDir(): string {
  return path.join(dataDir(), 'exports');
}
