import { create } from 'zustand';
import type { StreamKind } from '../lib/types';

interface MetricsStore {
  micLevelDb: number;
  refLevelDb: number;
  erleDb: number;
  micConnected: boolean;
  refConnected: boolean;
  frameDropsMic: number;
  frameDropsRef: number;

  setLevel: (stream: StreamKind, db: number) => void;
  setErle: (db: number) => void;
  setSttConnected: (stream: StreamKind, connected: boolean) => void;
  incFrameDrop: (stream: StreamKind) => void;
  reset: () => void;
}

const INITIAL = {
  micLevelDb: -120,
  refLevelDb: -120,
  erleDb: 0,
  micConnected: false,
  refConnected: false,
  frameDropsMic: 0,
  frameDropsRef: 0,
};

export const useMetricsStore = create<MetricsStore>((set) => ({
  ...INITIAL,

  setLevel: (stream, db) =>
    set(stream === 'mic' ? { micLevelDb: db } : { refLevelDb: db }),

  setErle: (db) => set({ erleDb: db }),

  setSttConnected: (stream, connected) =>
    set(stream === 'mic' ? { micConnected: connected } : { refConnected: connected }),

  incFrameDrop: (stream) =>
    set((s) =>
      stream === 'mic'
        ? { frameDropsMic: s.frameDropsMic + 1 }
        : { frameDropsRef: s.frameDropsRef + 1 },
    ),

  reset: () => set(INITIAL),
}));
