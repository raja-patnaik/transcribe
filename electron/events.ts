import { BrowserWindow } from 'electron';

export const APP_EVENTS = [
  'transcript-partial',
  'transcript-final',
  'transcript-speaker-rename',
  'session-started',
  'session-ended',
  'session-error',
  'capture-error',
] as const;

export type AppEvent = (typeof APP_EVENTS)[number];

export function broadcast<T>(channel: AppEvent, payload: T): void {
  for (const win of BrowserWindow.getAllWindows()) {
    if (!win.isDestroyed()) {
      win.webContents.send(channel, payload);
    }
  }
}
