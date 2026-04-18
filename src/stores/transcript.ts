import { create } from 'zustand';
import type { StreamKind, TranscriptLine } from '../lib/types';

interface TranscriptStore {
  lines: TranscriptLine[];
  partials: Record<StreamKind, TranscriptLine | null>;
  speakerRenames: Record<string, string>;

  addFinal: (line: TranscriptLine) => void;
  setPartial: (stream: StreamKind, line: TranscriptLine) => void;
  clearPartial: (stream: StreamKind) => void;
  renameSpeaker: (from: string, to: string) => void;
  replace: (lines: TranscriptLine[]) => void;
  clear: () => void;
}

export const useTranscriptStore = create<TranscriptStore>((set) => ({
  lines: [],
  partials: { mic: null, ref: null },
  speakerRenames: {},

  addFinal: (line) =>
    set((s) => {
      const speaker = s.speakerRenames[line.speaker] ?? line.speaker;
      const next = [...s.lines, { ...line, speaker, isPartial: false }].sort(
        (a, b) => a.offsetMs - b.offsetMs
      );
      return {
        lines: next,
        partials: { ...s.partials, [line.stream]: null },
      };
    }),

  setPartial: (stream, line) =>
    set((s) => {
      const speaker = s.speakerRenames[line.speaker] ?? line.speaker;
      return {
        partials: { ...s.partials, [stream]: { ...line, speaker, isPartial: true } },
      };
    }),

  clearPartial: (stream) =>
    set((s) => ({ partials: { ...s.partials, [stream]: null } })),

  renameSpeaker: (from, to) =>
    set((s) => ({
      speakerRenames: { ...s.speakerRenames, [from]: to },
      lines: s.lines.map((l) => (l.speaker === from ? { ...l, speaker: to } : l)),
      partials: {
        mic: s.partials.mic && s.partials.mic.speaker === from ? { ...s.partials.mic, speaker: to } : s.partials.mic,
        ref: s.partials.ref && s.partials.ref.speaker === from ? { ...s.partials.ref, speaker: to } : s.partials.ref,
      },
    })),

  replace: (lines) => set({ lines, partials: { mic: null, ref: null } }),
  clear: () => set({ lines: [], partials: { mic: null, ref: null }, speakerRenames: {} }),
}));
