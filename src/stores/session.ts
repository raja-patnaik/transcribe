import { create } from 'zustand';
import { api } from '../lib/api';
import type { SessionState } from '../lib/types';

interface SessionStore {
  state: SessionState;
  sessionId: string | null;
  startedAt: number | null;
  title: string | null;
  error: string | null;

  setState: (patch: Partial<Omit<SessionStore, 'setState' | 'start' | 'stop' | 'pause' | 'resume'>>) => void;
  start: (title?: string) => Promise<void>;
  stop: () => Promise<void>;
  pause: () => Promise<void>;
  resume: () => Promise<void>;
  refresh: () => Promise<void>;
}

export const useSessionStore = create<SessionStore>((set) => ({
  state: 'idle',
  sessionId: null,
  startedAt: null,
  title: null,
  error: null,

  setState: (patch) => set(patch),

  start: async (title) => {
    set({ state: 'starting', error: null });
    try {
      const id = await api.startSession(title);
      set({ state: 'recording', sessionId: id, startedAt: Date.now(), title: title ?? null });
    } catch (e) {
      set({ state: 'idle', error: String(e) });
      throw e;
    }
  },

  stop: async () => {
    set({ state: 'stopping' });
    try {
      await api.stopSession();
    } finally {
      set({ state: 'idle', sessionId: null, startedAt: null, title: null });
    }
  },

  pause: async () => {
    await api.pauseSession();
    set({ state: 'paused' });
  },

  resume: async () => {
    await api.resumeSession();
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
