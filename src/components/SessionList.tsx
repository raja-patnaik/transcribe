import { useEffect, useState } from 'react';
import { Trash2, FileDown } from 'lucide-react';
import { api } from '../lib/api';
import type { SessionSummaryDto } from '../lib/types';
import { formatDateTime, formatDuration } from '../lib/format';

interface Props {
  onSelect: (id: string) => void;
}

export function SessionList({ onSelect }: Props) {
  const [sessions, setSessions] = useState<SessionSummaryDto[]>([]);
  const [loading, setLoading] = useState(true);

  const refresh = async () => {
    setLoading(true);
    try {
      const rows = await api.listSessions(100, 0);
      setSessions(rows);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    refresh();
  }, []);

  const onDelete = async (id: string) => {
    if (!confirm('Delete this session permanently?')) return;
    await api.deleteSession(id);
    refresh();
  };

  const onExport = async (id: string) => {
    try {
      const path = await api.exportTranscript(id, 'txt');
      alert(`Exported to: ${path}`);
    } catch (e) {
      alert(`Export failed: ${e}`);
    }
  };

  if (loading) {
    return <div className="p-6 text-neutral-500 text-sm">Loading…</div>;
  }

  if (sessions.length === 0) {
    return (
      <div className="p-6 text-neutral-500 text-sm">
        No recordings yet. Start one from the Live tab.
      </div>
    );
  }

  return (
    <div className="overflow-y-auto">
      {sessions.map((s) => (
        <div
          key={s.id}
          className="group border-b border-neutral-800 px-4 py-3 hover:bg-neutral-900/50 cursor-pointer flex items-center gap-3"
          onClick={() => onSelect(s.id)}
        >
          <div className="flex-1 min-w-0">
            <div className="text-sm text-neutral-100 truncate">
              {s.title ?? 'Untitled session'}
            </div>
            <div className="text-xs text-neutral-500 flex gap-3 mt-0.5">
              <span>{formatDateTime(s.started_at)}</span>
              {s.duration_ms != null && <span>{formatDuration(s.duration_ms)}</span>}
              <span>{s.line_count} lines</span>
            </div>
          </div>
          <button
            onClick={(e) => {
              e.stopPropagation();
              onExport(s.id);
            }}
            className="opacity-0 group-hover:opacity-100 p-1.5 rounded hover:bg-neutral-700 text-neutral-400"
            aria-label="Export"
          >
            <FileDown className="h-4 w-4" />
          </button>
          <button
            onClick={(e) => {
              e.stopPropagation();
              onDelete(s.id);
            }}
            className="opacity-0 group-hover:opacity-100 p-1.5 rounded hover:bg-neutral-700 text-red-400"
            aria-label="Delete"
          >
            <Trash2 className="h-4 w-4" />
          </button>
        </div>
      ))}
    </div>
  );
}
