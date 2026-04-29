import { create } from 'zustand';
import { api } from '../lib/api';
import type { SessionState } from '../lib/types';
import { audioPipeline } from '../audio/pipeline';
import { sttManager } from '../audio/stt';
import { useMetricsStore } from './metrics';
import { useSettingsStore } from './settings';
import { useTranscriptStore } from './transcript';

interface SessionStore {
  state: SessionState;
  sessionId: string | null;
  startedAt: number | null;
  title: string | null;
  error: string | null;

  setState: (patch: Partial<Omit<SessionStore, 'setState' | 'start' | 'stop' | 'pause' | 'resume' | 'refresh'>>) => void;
  start: (title?: string) => Promise<void>;
  stop: () => Promise<void>;
  pause: () => Promise<void>;
  resume: () => Promise<void>;
  refresh: () => Promise<void>;
}

let unsubscribeFrames: (() => void) | null = null;

export const useSessionStore = create<SessionStore>((set) => ({
  state: 'idle',
  sessionId: null,
  startedAt: null,
  title: null,
  error: null,

  setState: (patch) => set(patch),

  start: async (title) => {
    set({ state: 'starting', error: null });
    useMetricsStore.getState().reset();
    useTranscriptStore.getState().clear();

    let sessionId: string | null = null;
    try {
      sessionId = await api.startSession(title);
      const startedAt = Date.now();

      const language = useSettingsStore.getState().settings?.language ?? 'en-US';
      await sttManager.start({ sessionId, startedAt, language });

      unsubscribeFrames = audioPipeline.onFrame((frame) => {
        sttManager.pushFrame(frame);
        const m = useMetricsStore.getState();
        m.setLevel(frame.stream, frame.levelDb);
        if (frame.stream === 'mic') m.setErle(frame.erleDb);
      });

      await audioPipeline.start();

      set({ state: 'recording', sessionId, startedAt, title: title ?? null });
    } catch (e) {
      console.error('[session.start]', e);
      await teardownPipeline();
      if (sessionId) {
        try {
          await api.stopSession();
        } catch {
          /* ignore teardown errors during failed start */
        }
      }
      set({ state: 'idle', sessionId: null, startedAt: null, title: null, error: String(e) });
      throw e;
    }
  },

  stop: async () => {
    set({ state: 'stopping' });
    await teardownPipeline();
    try {
      await api.stopSession();
    } finally {
      set({ state: 'idle', sessionId: null, startedAt: null, title: null });
    }
  },

  pause: async () => {
    await api.pauseSession();
    audioPipeline.setMuted(true);
    set({ state: 'paused' });
  },

  resume: async () => {
    await api.resumeSession();
    audioPipeline.setMuted(false);
    set({ state: 'recording' });
  },

  refresh: async () => {
    const dto = await api.getSessionState();
    set({
      state: dto.state,
      sessionId: dto.session_id,
      startedAt: dto.started_at,
      title: dto.title,
    });
  },
}));

async function teardownPipeline(): Promise<void> {
  if (unsubscribeFrames) {
    unsubscribeFrames();
    unsubscribeFrames = null;
  }
  try {
    await sttManager.stop();
  } catch (err) {
    console.error('[session] stt teardown failed', err);
  }
  try {
    await audioPipeline.stop();
  } catch (err) {
    console.error('[session] pipeline teardown failed', err);
  }
}
