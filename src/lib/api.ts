import type {
  AudioSourceDto,
  AzureTokenDto,
  ExportFormat,
  SessionStateDto,
  SessionSummaryDto,
  SettingsDto,
  SettingsPatchDto,
  TranscriptLineDto,
} from './types';

const invoke = <T>(cmd: string, args?: unknown) => window.api.invoke<T>(cmd, args);

export const api = {
  startSession: (title?: string) => invoke<string>('start_session', { title }),
  stopSession: () => invoke<void>('stop_session'),
  pauseSession: () => invoke<void>('pause_session'),
  resumeSession: () => invoke<void>('resume_session'),
  getSessionState: () => invoke<SessionStateDto>('get_session_state'),
  listSessions: (limit = 50, offset = 0) =>
    invoke<SessionSummaryDto[]>('list_sessions', { limit, offset }),
  getTranscript: (id: string) => invoke<TranscriptLineDto[]>('get_transcript', { id }),
  renameSpeaker: (sessionId: string, from: string, to: string) =>
    invoke<void>('rename_speaker', { sessionId, from, to }),
  deleteSession: (id: string) => invoke<void>('delete_session', { id }),
  exportTranscript: (id: string, format: ExportFormat) =>
    invoke<string>('export_transcript', { id, format }),
  setAzureCredentials: (key: string, region: string) =>
    invoke<void>('set_azure_credentials', { key, region }),
  hasAzureCredentials: () => invoke<boolean>('has_azure_credentials'),
  getSettings: () => invoke<SettingsDto>('get_settings'),
  updateSettings: (patch: SettingsPatchDto) => invoke<void>('update_settings', { patch }),
  checkMicrophonePermission: () => invoke<boolean>('check_microphone_permission'),
  requestMicrophonePermission: () => invoke<boolean>('request_microphone_permission'),
  getAzureToken: () => invoke<AzureTokenDto>('get_azure_token'),
  listAudioSources: () => invoke<AudioSourceDto[]>('list_audio_sources'),
  appendTranscriptLine: (line: TranscriptLineDto) =>
    invoke<void>('append_transcript_line', { line }),
};
