import { randomUUID } from 'node:crypto';
import { broadcast } from '../events.js';
import type { SessionState, SessionStateDto } from '../dto.js';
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
}

export const session = new SessionManager();
