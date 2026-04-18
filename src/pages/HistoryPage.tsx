import { useState } from 'react';
import { ArrowLeft } from 'lucide-react';
import { SessionList } from '../components/SessionList';
import { TranscriptLine as LineView } from '../components/TranscriptLine';
import { api } from '../lib/api';
import type { TranscriptLine } from '../lib/types';

export function HistoryPage() {
  const [selected, setSelected] = useState<string | null>(null);
  const [lines, setLines] = useState<TranscriptLine[]>([]);
  const [loading, setLoading] = useState(false);

  const openSession = async (id: string) => {
    setSelected(id);
    setLoading(true);
    try {
      const dto = await api.getTranscript(id);
      setLines(
        dto.map((l) => ({
          id: l.id,
          stream: l.stream,
          speaker: l.speaker,
          text: l.text,
          offsetMs: l.offset_ms,
          confidence: l.confidence,
          isPartial: false,
        }))
      );
    } finally {
      setLoading(false);
    }
  };

  if (selected) {
    return (
      <div className="flex-1 flex flex-col min-h-0">
        <div className="px-6 py-4 border-b border-neutral-800 flex items-center gap-3">
          <button
            onClick={() => {
              setSelected(null);
              setLines([]);
            }}
            className="p-1.5 rounded hover:bg-neutral-800 text-neutral-400"
          >
            <ArrowLeft className="h-4 w-4" />
          </button>
          <h1 className="text-lg font-semibold">Session transcript</h1>
        </div>
        <div className="flex-1 overflow-y-auto py-2">
          {loading ? (
            <div className="p-6 text-neutral-500 text-sm">Loading…</div>
          ) : lines.length === 0 ? (
            <div className="p-6 text-neutral-500 text-sm">No transcript lines.</div>
          ) : (
            lines.map((l) => <LineView key={l.id} line={l} />)
          )}
        </div>
      </div>
    );
  }

  return (
    <div className="flex-1 flex flex-col min-h-0">
      <div className="px-6 py-4 border-b border-neutral-800">
        <h1 className="text-lg font-semibold">History</h1>
        <p className="text-xs text-neutral-500">Past recordings stored on this machine.</p>
      </div>
      <SessionList onSelect={openSession} />
    </div>
  );
}
