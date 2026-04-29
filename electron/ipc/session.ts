import { randomUUID } from 'node:crypto';
import { broadcast } from '../events.js';
import type { LiveMetricsDto, SessionState, SessionStateDto } from '../dto.js';
import * as storage from './storage.js';

interface ActiveSession {
  id: string;
  startedAt: number;
  title: string | null;
}

export class SessionManager {
  private state: SessionState = 'idle';
  private active: ActiveSession | null = null;

  stateDto(): SessionStateDto {
    return {
      state: this.state,
      session_id: this.active?.id ?? null,
      started_at: this.active?.startedAt ?? null,
      title: this.active?.title ?? null,
    };
  }

  async start(title: string | null, language: string, aecEnabled: boolean): Promise<string> {
    if (this.state !== 'idle') {
      throw new Error(`cannot start session in state '${this.state}'`);
    }
    this.state = 'starting';
    const id = randomUUID();
    const startedAt = Date.now();

    storage.createSession({ id, title, language, aec_enabled: aecEnabled });

    this.active = { id, startedAt, title };
    this.state = 'recording';

    broadcast('session-started', { session_id: id, started_at: startedAt, title });

    // SPEC-TODO: launch audio capture (mic + loopback), AEC pipeline, and Azure STT
    // websocket clients here. The Tauri/Rust pipeline (cpal + WebRTC AEC3 +
    // tokio-tungstenite) does not port directly to Node.js. Options for this
    // milestone: (1) navigator.mediaDevices.getUserMedia / getDisplayMedia in the
    // renderer plus a worker for AEC, (2) a native node addon (naudiodon /
    // node-portaudio), or (3) ship a Rust sidecar binary spawned by Electron.
    // Until then, sessions persist with no transcript lines.

    return id;
  }

  async stop(): Promise<void> {
    if (!this.active) {
      this.state = 'idle';
      return;
    }
    this.state = 'stopping';
    const endedAt = Date.now();
    const duration = endedAt - this.active.startedAt;

    storage.finalizeSession(this.active.id, endedAt, duration);

    const finishedId = this.active.id;
    this.active = null;
    this.state = 'idle';

    broadcast('session-ended', {
      session_id: finishedId,
      ended_at: endedAt,
      duration_ms: duration,
    });
  }

  async pause(): Promise<void> {
    if (this.state !== 'recording') {
      throw new Error(`cannot pause from state '${this.state}'`);
    }
    this.state = 'paused';
  }

  async resume(): Promise<void> {
    if (this.state !== 'paused') {
      throw new Error(`cannot resume from state '${this.state}'`);
    }
    this.state = 'recording';
  }

  async renameSpeaker(sessionId: string, from: string, to: string): Promise<void> {
    storage.renameSpeaker(sessionId, from, to);
    broadcast('transcript-speaker-rename', { old: from, new: to });
  }

  metrics(): LiveMetricsDto {
    return {
      erle_db: 0,
      frame_drops_mic: 0,
      frame_drops_ref: 0,
      qpc_drift_ms: 0,
      stt_mic_connected: false,
      stt_ref_connected: false,
      stt_mic_latency_ms: 0,
      stt_ref_latency_ms: 0,
      audio_level_mic_db: -120,
      audio_level_ref_db: -120,
    };
  }
}

export const session = new SessionManager();
