import { useMetricsStore } from '../stores/metrics';
import { useSettingsStore } from '../stores/settings';

export function StatusBar() {
  const micConnected = useMetricsStore((s) => s.micConnected);
  const refConnected = useMetricsStore((s) => s.refConnected);
  const micLevelDb = useMetricsStore((s) => s.micLevelDb);
  const refLevelDb = useMetricsStore((s) => s.refLevelDb);
  const erleDb = useMetricsStore((s) => s.erleDb);
  const frameDropsMic = useMetricsStore((s) => s.frameDropsMic);
  const frameDropsRef = useMetricsStore((s) => s.frameDropsRef);
  const devMode = useSettingsStore((s) => s.settings?.dev_mode ?? false);

  return (
    <div className="h-8 border-t border-neutral-800 px-3 flex items-center gap-4 text-xs text-neutral-400">
      <StatusDot connected={micConnected} label="mic stt" />
      <StatusDot connected={refConnected} label="ref stt" />
      <VuMeter db={micLevelDb} label="mic" />
      <VuMeter db={refLevelDb} label="ref" />
      {devMode && (
        <div className="ml-auto flex items-center gap-3 font-mono">
          <span>ERLE {erleDb.toFixed(1)} dB</span>
          <span>drops {frameDropsMic}/{frameDropsRef}</span>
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
