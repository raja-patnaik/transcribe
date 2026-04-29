import { ipcMain, systemPreferences } from 'electron';
import type {
  AudioSourceDto,
  AzureTokenDto,
  ExportFormat,
  SessionStateDto,
  SessionSummaryDto,
  SettingsPatchDto,
  TranscriptLineDto,
} from '../dto.js';
import { applyPatch, loadSettings } from './settings.js';
import * as secrets from './secrets.js';
import * as storage from './storage.js';
import { exportTranscript } from './exports.js';
import { session } from './session.js';
import { listAudioSources } from './audio-sources.js';
import { getAzureToken, clearTokenCache } from './azure-token.js';
import { appendTranscriptLine } from './transcripts.js';

type Handler = (args: any) => Promise<unknown> | unknown;

const handlers: Record<string, Handler> = {
  start_session: async (args: { title?: string }) => {
    const settings = loadSettings();
    return session.start(args?.title ?? null, settings.language, settings.aec_enabled);
  },

  stop_session: async () => {
    await session.stop();
  },

  pause_session: async () => {
    await session.pause();
  },

  resume_session: async () => {
    await session.resume();
  },

  get_session_state: (): SessionStateDto => session.stateDto(),

  list_sessions: (args: { limit?: number; offset?: number }): SessionSummaryDto[] => {
    const limit = args?.limit ?? 50;
    const offset = args?.offset ?? 0;
    return storage.listSessions(limit, offset).map((row) => ({
      id: row.id,
      title: row.title,
      started_at: row.started_at,
      ended_at: row.ended_at,
      duration_ms: row.duration_ms,
      line_count: row.line_count,
    }));
  },

  get_transcript: (args: { id: string }): TranscriptLineDto[] => {
    return storage.getTranscript(args.id).map((row) => ({
      id: row.id,
      session_id: row.session_id,
      offset_ms: row.offset_ms,
      stream: row.stream,
      speaker: row.speaker,
      text: row.text,
      confidence: row.confidence,
    }));
  },

  rename_speaker: async (args: { sessionId: string; from: string; to: string }) => {
    await session.renameSpeaker(args.sessionId, args.from, args.to);
  },

  delete_session: (args: { id: string }) => {
    storage.deleteSession(args.id);
  },

  export_transcript: (args: { id: string; format: ExportFormat }) => {
    const sessionRow = storage.getSession(args.id);
    if (!sessionRow) throw new Error('session not found');
    const lines = storage.getTranscript(args.id);
    return exportTranscript(sessionRow, lines, args.format);
  },

  set_azure_credentials: (args: { key: string; region: string }) => {
    secrets.setAzureCredentials(args.key, args.region);
    clearTokenCache();
  },

  has_azure_credentials: () => secrets.hasAzureCredentials(),

  get_azure_token: async (): Promise<AzureTokenDto> => getAzureToken(),

  list_audio_sources: async (): Promise<AudioSourceDto[]> => listAudioSources(),

  append_transcript_line: (args: { line: TranscriptLineDto }) => {
    appendTranscriptLine(args.line);
  },

  get_settings: () => loadSettings(),

  update_settings: (args: { patch: SettingsPatchDto }) => {
    applyPatch(args.patch);
  },

  check_microphone_permission: () => checkMicConsent(),

  request_microphone_permission: async () => {
    if (process.platform === 'darwin') {
      return systemPreferences.askForMediaAccess('microphone');
    }
    return checkMicConsent();
  },
};

function checkMicConsent(): boolean {
  if (process.platform === 'darwin' || process.platform === 'win32') {
    const status = systemPreferences.getMediaAccessStatus('microphone');
    return status === 'granted' || status === 'unknown' || status === 'not-determined';
  }
  return true;
}

export function registerIpcHandlers(): void {
  for (const [name, handler] of Object.entries(handlers)) {
    ipcMain.handle(name, async (_event, args) => {
      try {
        return await handler(args);
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        throw new Error(msg);
      }
    });
  }
}
