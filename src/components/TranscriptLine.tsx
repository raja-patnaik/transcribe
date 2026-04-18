import { useState } from 'react';
import { Copy, Pencil } from 'lucide-react';
import type { TranscriptLine as Line } from '../lib/types';
import { formatOffset, speakerColorClass, speakerInitials } from '../lib/format';

interface Props {
  line: Line;
  onRenameSpeaker?: (from: string) => void;
}

export function TranscriptLine({ line, onRenameSpeaker }: Props) {
  const [hover, setHover] = useState(false);

  const copy = () => {
    navigator.clipboard.writeText(`[${formatOffset(line.offsetMs)}] ${line.speaker}: ${line.text}`);
  };

  return (
    <div
      className={`group flex gap-3 px-4 py-1.5 ${
        line.isPartial ? 'opacity-60' : ''
      } hover:bg-neutral-900/40`}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
    >
      <span className="font-mono text-xs text-neutral-500 pt-0.5 shrink-0 w-12">
        {formatOffset(line.offsetMs)}
      </span>
      <div className="min-w-0 flex-1">
        <span
          className={`inline-flex items-center justify-center h-5 min-w-[1.25rem] px-1 mr-2 rounded text-[10px] font-semibold bg-neutral-800 border border-neutral-700 ${speakerColorClass(line.speaker)}`}
          title={line.speaker}
        >
          {speakerInitials(line.speaker)}
        </span>
        <span className={`text-xs font-semibold ${speakerColorClass(line.speaker)}`}>
          {line.speaker}
        </span>
        <span className="text-sm text-neutral-200 ml-2 break-words">{line.text}</span>
      </div>
      {hover && !line.isPartial && (
        <div className="flex items-start gap-1 shrink-0">
          <button
            onClick={copy}
            className="p-1 rounded hover:bg-neutral-700 text-neutral-400"
            aria-label="Copy line"
          >
            <Copy className="h-3.5 w-3.5" />
          </button>
          {onRenameSpeaker && (
            <button
              onClick={() => onRenameSpeaker(line.speaker)}
              className="p-1 rounded hover:bg-neutral-700 text-neutral-400"
              aria-label="Rename speaker"
            >
              <Pencil className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      )}
    </div>
  );
}
