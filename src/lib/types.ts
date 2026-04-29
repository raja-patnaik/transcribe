export type SessionState = 'idle' | 'starting' | 'recording' | 'paused' | 'stopping';

export type StreamKind = 'mic' | 'ref';

export interface SessionStateDto {
  state: SessionState;
  session_id: string | null;
  started_at: number | null;
  title: string | null;
}

export interface SessionSummaryDto {
  id: string;
  title: string | null;
  started_at: number;
  ended_at: number | null;
  duration_ms: number | null;
  line_count: number;
}

export interface TranscriptLineDto {
  id: string;
  session_id: string;
  offset_ms: number;
  stream: StreamKind;
  speaker: string;
  text: string;
  confidence: number | null;
}

export interface SettingsDto {
  language: string;
  aec_enabled: boolean;
  headphones_mode: boolean;
  hotkey_record_toggle: string;
  auto_start_on_launch: boolean;
  export_format_default: string;
  snowflake_sync_enabled: boolean;
  theme: string;
  dev_mode: boolean;
}

export type SettingsPatchDto = Partial<SettingsDto>;

export interface LiveMetricsDto {
  erle_db: number;
  frame_drops_mic: number;
  frame_drops_ref: number;
  qpc_drift_ms: number;
  stt_mic_connected: boolean;
  stt_ref_connected: boolean;
  stt_mic_latency_ms: number;
  stt_ref_latency_ms: number;
  audio_level_mic_db: number;
  audio_level_ref_db: number;
}

export type ExportFormat = 'txt' | 'md' | 'json' | 'srt' | 'vtt';

export interface AudioSourceDto {
  id: string;
  name: string;
}

export interface AzureTokenDto {
  token: string;
  region: string;
}

export interface TranscriptLine {
  id: string;
  stream: StreamKind;
  speaker: string;
  text: string;
  offsetMs: number;
  confidence: number | null;
  isPartial: boolean;
}

export interface PartialEvent {
  stream: StreamKind;
  text: string;
  speaker: string;
  offset_ms: number;
}

export interface FinalEvent {
  id: string;
  stream: StreamKind;
  text: string;
  speaker: string;
  offset_ms: number;
  confidence: number | null;
}

export interface RenameEvent {
  old: string;
  new: string;
}

export interface SessionStartedEvent {
  session_id: string;
  started_at: number;
  title: string | null;
}

export interface SessionEndedEvent {
  session_id: string;
  ended_at: number;
  duration_ms: number;
}

export interface SessionErrorEvent {
  session_id: string | null;
  message: string;
}
