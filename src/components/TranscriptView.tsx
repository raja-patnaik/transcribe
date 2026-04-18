import { useVirtualizer } from '@tanstack/react-virtual';
import { useEffect, useMemo, useRef } from 'react';
import { useTranscriptStore } from '../stores/transcript';
import { TranscriptLine } from './TranscriptLine';

interface Props {
  onRenameSpeaker?: (from: string) => void;
}

export function TranscriptView({ onRenameSpeaker }: Props) {
  const lines = useTranscriptStore((s) => s.lines);
  const partials = useTranscriptStore((s) => s.partials);

  const items = useMemo(() => {
    const all = [...lines];
    if (partials.mic) all.push(partials.mic);
    if (partials.ref) all.push(partials.ref);
    return all;
  }, [lines, partials]);

  const parentRef = useRef<HTMLDivElement>(null);
  const stickToBottomRef = useRef(true);

  const virtualizer = useVirtualizer({
    count: items.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => 40,
    overscan: 8,
  });

  useEffect(() => {
    const el = parentRef.current;
    if (!el) return;
    const onScroll = () => {
      const atBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
      stickToBottomRef.current = atBottom;
    };
    el.addEventListener('scroll', onScroll, { passive: true });
    return () => el.removeEventListener('scroll', onScroll);
  }, []);

  useEffect(() => {
    if (stickToBottomRef.current && items.length > 0) {
      virtualizer.scrollToIndex(items.length - 1, { align: 'end' });
    }
  }, [items.length, virtualizer]);

  if (items.length === 0) {
    return (
      <div className="flex-1 flex items-center justify-center text-neutral-500 text-sm">
        No transcript yet — start recording to begin.
      </div>
    );
  }

  return (
    <div ref={parentRef} className="flex-1 overflow-y-auto">
      <div style={{ height: virtualizer.getTotalSize(), position: 'relative' }}>
        {virtualizer.getVirtualItems().map((v) => {
          const line = items[v.index];
          return (
            <div
              key={`${line.id}-${v.index}`}
              ref={virtualizer.measureElement}
              data-index={v.index}
              style={{
                position: 'absolute',
                top: 0,
                left: 0,
                right: 0,
                transform: `translateY(${v.start}px)`,
              }}
            >
              <TranscriptLine line={line} onRenameSpeaker={onRenameSpeaker} />
            </div>
          );
        })}
      </div>
    </div>
  );
}
