import { useEffect, useState } from 'react';
import { useSessionStore } from '../stores/session';
import { useTranscriptStore } from '../stores/transcript';
import { api } from '../lib/api';

interface Props {
  from: string | null;
  onClose: () => void;
}

export function SpeakerRenameDialog({ from, onClose }: Props) {
  const [value, setValue] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const sessionId = useSessionStore((s) => s.sessionId);
  const renameSpeaker = useTranscriptStore((s) => s.renameSpeaker);

  useEffect(() => {
    setValue(from ?? '');
  }, [from]);

  if (!from) return null;

  const onSubmit = async () => {
    if (!sessionId || !value.trim() || value === from) {
      onClose();
      return;
    }
    setSubmitting(true);
    try {
      await api.renameSpeaker(sessionId, from, value.trim());
      renameSpeaker(from, value.trim());
    } finally {
      setSubmitting(false);
      onClose();
    }
  };

  return (
    <div className="fixed inset-0 bg-black/60 flex items-center justify-center z-50">
      <div className="bg-neutral-900 border border-neutral-700 rounded-lg p-5 w-80 shadow-xl">
        <h3 className="text-sm font-semibold text-neutral-100 mb-1">Rename speaker</h3>
        <p className="text-xs text-neutral-500 mb-3">
          Replace <span className="font-mono">{from}</span> across this session.
        </p>
        <input
          autoFocus
          value={value}
          onChange={(e) => setValue(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter') onSubmit();
            if (e.key === 'Escape') onClose();
          }}
          className="w-full rounded bg-neutral-800 border border-neutral-700 px-2 py-1.5 text-sm text-neutral-100 outline-none focus:border-blue-500"
        />
        <div className="flex justify-end gap-2 mt-4">
          <button
            onClick={onClose}
            className="px-3 py-1.5 text-sm text-neutral-400 hover:text-neutral-100"
          >
            Cancel
          </button>
          <button
            onClick={onSubmit}
            disabled={submitting || !value.trim()}
            className="px-3 py-1.5 text-sm rounded bg-blue-600 hover:bg-blue-500 text-white disabled:opacity-50"
          >
            Rename
          </button>
        </div>
      </div>
    </div>
  );
}
