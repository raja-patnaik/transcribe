import { useEffect, useState } from 'react';
import { api } from '../lib/api';
import type { LiveMetricsDto } from '../lib/types';
import { useSettingsStore } from '../stores/settings';
import { useSessionStore } from '../stores/session';

export function StatusBar() {
  const [metrics, setMetrics] = useState<LiveMetricsDto | null>(null);
  const state = useSessionStore((s) => s.state);
  const devMode = useSettingsStore((s) => s.settings?.dev_mode ?? false);

  useEffect(() => {
    if (state === 'idle') {
      setMetrics(null);
      return;
    }
    let cancelled = false;
    const tick = async () => {
      try {
        const m = await api.getMetrics();
        if (!cancelled) setMetrics(m);
      } catch {
        /* transient */
      }
    };
    tick();
    const id = window.setInterval(tick, 1000);
    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, [state]);

  return (
    <div className="h-8 border-t border-neutral-800 px-3 flex items-center gap-4 text-xs text-neutral-400">
      <StatusDot connected={metrics?.stt_mic_connected ?? false} label="mic stt" />
      <StatusDot connected={metrics?.stt_ref_connected ?? false} label="ref stt" />
      <VuMeter db={metrics?.audio_level_mic_db ?? -60} label="mic" />
      <VuMeter db={metrics?.audio_level_ref_db ?? -60} label="ref" />
      {devMode && metrics && (
        <div className="ml-auto flex items-center gap-3 font-mono">
          <span>ERLE {metrics.erle_db.toFixed(1)} dB</span>
          <span>drops {metrics.frame_drops_mic}/{metrics.frame_drops_ref}</span>
        </div>
      )}
    </div>
  );
}

function StatusDot({ connected, label }: { connected: boolean; label: string }) {
  return (
    <div className="flex items-center gap-1.5">
      <span
        className={`h-2 w-2 rounded-full ${
          connected ? 'bg-emerald-500' : 'bg-neutral-600'
        }`}
      />
      <span>{label}</span>
    </div>
  );
}

function VuMeter({ db, label }: { db: number; label: string }) {
  const pct = Math.max(0, Math.min(100, ((db + 60) / 60) * 100));
  return (
    <div className="flex items-center gap-1.5">
      <span>{label}</span>
      <div className="h-1.5 w-20 bg-neutral-800 rounded overflow-hidden">
        <div
          className="h-full bg-emerald-500/70"
          style={{ width: `${pct}%` }}
        />
      </div>
    </div>
  );
}
