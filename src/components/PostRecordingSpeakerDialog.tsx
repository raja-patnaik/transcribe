import { useEffect, useState } from 'react';
import { useTranscriptStore } from '../stores/transcript';
import { api } from '../lib/api';
import { speakerColorClass, speakerInitials } from '../lib/format';

interface Props {
  sessionId: string | null;
  speakers: string[];
  onClose: () => void;
}

export function PostRecordingSpeakerDialog({ sessionId, speakers, onClose }: Props) {
  const [names, setNames] = useState<Record<string, string>>({});
  const [submitting, setSubmitting] = useState(false);
  const renameSpeaker = useTranscriptStore((s) => s.renameSpeaker);

  useEffect(() => {
    const init: Record<string, string> = {};
    for (const s of speakers) init[s] = '';
    setNames(init);
  }, [speakers]);

  if (!sessionId || speakers.length === 0) return null;

  const onSubmit = async () => {
    setSubmitting(true);
    try {
      for (const from of speakers) {
        const to = names[from]?.trim();
        if (!to || to === from) continue;
        await api.renameSpeaker(sessionId, from, to);
        renameSpeaker(from, to);
      }
    } finally {
      setSubmitting(false);
      onClose();
    }
  };

  return (
    <div className="fixed inset-0 bg-black/60 flex items-center justify-center z-50">
      <div className="bg-neutral-900 border border-neutral-700 rounded-lg p-5 w-[28rem] shadow-xl">
        <h3 className="text-sm font-semibold text-neutral-100 mb-1">Name the speakers</h3>
        <p className="text-xs text-neutral-500 mb-4">
          We detected {speakers.length} speakers in this recording. Enter names to replace the
          default labels across the transcript. Leave blank to keep as-is.
        </p>
        <div className="space-y-2 max-h-72 overflow-y-auto">
          {speakers.map((from) => (
            <div key={from} className="flex items-center gap-3">
              <span
                className={`inline-flex items-center justify-center h-7 min-w-[1.75rem] px-1.5 rounded text-xs font-semibold bg-neutral-800 border border-neutral-700 ${speakerColorClass(from)}`}
              >
                {speakerInitials(from)}
              </span>
              <span className={`text-xs font-semibold w-16 shrink-0 ${speakerColorClass(from)}`}>
                {from}
              </span>
              <input
                autoFocus={from === speakers[0]}
                value={names[from] ?? ''}
                onChange={(e) => setNames((n) => ({ ...n, [from]: e.target.value }))}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') onSubmit();
                  if (e.key === 'Escape') onClose();
                }}
                placeholder={`Name for ${from}`}
                className="flex-1 rounded bg-neutral-800 border border-neutral-700 px-2 py-1.5 text-sm text-neutral-100 outline-none focus:border-blue-500"
              />
            </div>
          ))}
        </div>
        <div className="flex justify-end gap-2 mt-4">
          <button
            onClick={onClose}
            disabled={submitting}
            className="px-3 py-1.5 text-sm text-neutral-400 hover:text-neutral-100 disabled:opacity-50"
          >
            Skip
          </button>
          <button
            onClick={onSubmit}
            disabled={submitting}
            className="px-3 py-1.5 text-sm rounded bg-blue-600 hover:bg-blue-500 text-white disabled:opacity-50"
          >
            Save names
          </button>
        </div>
      </div>
    </div>
  );
}
