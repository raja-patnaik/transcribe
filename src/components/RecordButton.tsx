import { Circle, Pause, Play, Square } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useSessionStore } from '../stores/session';
import { formatDuration } from '../lib/format';

export function RecordButton() {
  const state = useSessionStore((s) => s.state);
  const startedAt = useSessionStore((s) => s.startedAt);
  const start = useSessionStore((s) => s.start);
  const stop = useSessionStore((s) => s.stop);
  const pause = useSessionStore((s) => s.pause);
  const resume = useSessionStore((s) => s.resume);

  const [elapsed, setElapsed] = useState(0);

  useEffect(() => {
    if (state === 'recording' && startedAt) {
      const id = window.setInterval(() => setElapsed(Date.now() - startedAt), 500);
      return () => window.clearInterval(id);
    }
    if (state === 'idle') setElapsed(0);
  }, [state, startedAt]);

  const isRecording = state === 'recording';
  const isPaused = state === 'paused';
  const isActive = isRecording || isPaused;

  const onClickMain = async () => {
    try {
      if (state === 'idle') await start();
      else if (isActive) await stop();
    } catch (e) {
      console.error(e);
    }
  };

  const onClickPause = async () => {
    try {
      if (isRecording) await pause();
      else if (isPaused) await resume();
    } catch (e) {
      console.error(e);
    }
  };

  return (
    <div className="flex items-center gap-4">
      <button
        onClick={onClickMain}
        disabled={state === 'starting' || state === 'stopping'}
        className={`group relative h-16 w-16 rounded-full border-2 transition-all ${
          isActive
            ? 'border-red-500 bg-red-500/20 hover:bg-red-500/30'
            : 'border-neutral-600 bg-neutral-800 hover:bg-neutral-700'
        } flex items-center justify-center disabled:opacity-50`}
      >
        {isActive ? (
          <Square className="h-6 w-6 text-red-400 fill-red-500" />
        ) : (
          <Circle className="h-10 w-10 text-red-500 fill-red-500" />
        )}
        {isRecording && (
          <span className="absolute inset-0 rounded-full border-2 border-red-500/60 animate-ping" />
        )}
      </button>

      {isActive && (
        <button
          onClick={onClickPause}
          className="h-10 w-10 rounded-full border border-neutral-600 bg-neutral-800 hover:bg-neutral-700 flex items-center justify-center"
          aria-label={isPaused ? 'Resume' : 'Pause'}
        >
          {isPaused ? (
            <Play className="h-4 w-4 text-emerald-400" />
          ) : (
            <Pause className="h-4 w-4 text-amber-300" />
          )}
        </button>
      )}

      <div className="flex flex-col">
        <span className="text-xs uppercase tracking-wide text-neutral-500">
          {state}
        </span>
        <span className="font-mono text-2xl text-neutral-200">
          {formatDuration(elapsed)}
        </span>
      </div>
    </div>
  );
}
