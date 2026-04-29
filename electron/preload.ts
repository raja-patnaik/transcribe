import { contextBridge, ipcRenderer, type IpcRendererEvent } from 'electron';
import { APP_EVENTS, type AppEvent } from './events.js';

const COMMANDS = [
  'start_session',
  'stop_session',
  'pause_session',
  'resume_session',
  'get_session_state',
  'list_sessions',
  'get_transcript',
  'rename_speaker',
  'delete_session',
  'export_transcript',
  'set_azure_credentials',
  'has_azure_credentials',
  'get_settings',
  'update_settings',
  'check_microphone_permission',
  'request_microphone_permission',
  'get_azure_token',
  'list_audio_sources',
  'append_transcript_line',
] as const;

type Command = (typeof COMMANDS)[number];

const eventSet = new Set<string>(APP_EVENTS);
const commandSet = new Set<string>(COMMANDS);

contextBridge.exposeInMainWorld('api', {
  invoke: (cmd: Command, args?: unknown) => {
    if (!commandSet.has(cmd)) {
      return Promise.reject(new Error(`unknown command: ${cmd}`));
    }
    return ipcRenderer.invoke(cmd, args);
  },
  on: (event: AppEvent, handler: (payload: unknown) => void) => {
    if (!eventSet.has(event)) {
      throw new Error(`unknown event: ${event}`);
    }
    const listener = (_e: IpcRendererEvent, payload: unknown) => handler(payload);
    ipcRenderer.on(event, listener);
    return () => ipcRenderer.removeListener(event, listener);
  },
});
