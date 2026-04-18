import { useEffect, useState } from 'react';
import { useSettingsStore } from '../stores/settings';

export function SettingsPage() {
  const { settings, hasAzure, load, update, setAzure } = useSettingsStore();
  const [azureKey, setAzureKey] = useState('');
  const [azureRegion, setAzureRegion] = useState('');
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    load();
  }, [load]);

  if (!settings) return <div className="p-6 text-neutral-500 text-sm">Loading…</div>;

  const onSaveAzure = async () => {
    if (!azureKey || !azureRegion) return;
    setSaving(true);
    try {
      await setAzure(azureKey, azureRegion);
      setAzureKey('');
      setAzureRegion('');
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="flex-1 overflow-y-auto px-6 py-6 space-y-8">
      <div>
        <h1 className="text-lg font-semibold mb-1">Settings</h1>
        <p className="text-xs text-neutral-500">Configure STT credentials and app behavior.</p>
      </div>

      <Section title="Azure Speech" subtitle={hasAzure ? 'Credentials configured' : 'Not configured'}>
        <div className="grid grid-cols-[1fr_auto] gap-3 items-end max-w-xl">
          <Field label="Subscription key">
            <input
              type="password"
              value={azureKey}
              onChange={(e) => setAzureKey(e.target.value)}
              className="input"
              placeholder={hasAzure ? '••••••••  (replace)' : 'paste key here'}
            />
          </Field>
          <Field label="Region">
            <input
              value={azureRegion}
              onChange={(e) => setAzureRegion(e.target.value)}
              className="input w-32"
              placeholder="e.g. eastus"
            />
          </Field>
          <div className="col-span-2">
            <button
              onClick={onSaveAzure}
              disabled={saving || !azureKey || !azureRegion}
              className="btn-primary"
            >
              {saving ? 'Saving…' : 'Save credentials'}
            </button>
          </div>
        </div>
      </Section>

      <Section title="Audio">
        <div className="space-y-3 max-w-xl">
          <Toggle
            label="Echo cancellation"
            hint="Leave on unless you always wear headphones."
            checked={settings.aec_enabled}
            onChange={(v) => update({ aec_enabled: v })}
          />
          <Toggle
            label="Headphones mode"
            hint="Skip AEC entirely; improves CPU on low-end machines."
            checked={settings.headphones_mode}
            onChange={(v) => update({ headphones_mode: v })}
          />
          <Field label="Language">
            <select
              className="input"
              value={settings.language}
              onChange={(e) => update({ language: e.target.value })}
            >
              <option value="en-US">English (US)</option>
              <option value="en-GB">English (UK)</option>
              <option value="es-ES">Spanish (Spain)</option>
              <option value="fr-FR">French (France)</option>
              <option value="de-DE">German</option>
              <option value="ja-JP">Japanese</option>
              <option value="zh-CN">Chinese (Mandarin)</option>
            </select>
          </Field>
        </div>
      </Section>

      <Section title="Recording">
        <div className="space-y-3 max-w-xl">
          <Field label="Global hotkey">
            <input
              value={settings.hotkey_record_toggle}
              onChange={(e) => update({ hotkey_record_toggle: e.target.value })}
              className="input"
            />
          </Field>
          <Toggle
            label="Auto-start on launch"
            checked={settings.auto_start_on_launch}
            onChange={(v) => update({ auto_start_on_launch: v })}
          />
          <Field label="Default export format">
            <select
              value={settings.export_format_default}
              onChange={(e) => update({ export_format_default: e.target.value })}
              className="input"
            >
              <option value="txt">Plain text (.txt)</option>
              <option value="md">Markdown (.md)</option>
              <option value="json">JSON (.json)</option>
              <option value="srt">SubRip (.srt)</option>
              <option value="vtt">WebVTT (.vtt)</option>
            </select>
          </Field>
        </div>
      </Section>

      <Section title="Advanced">
        <div className="space-y-3 max-w-xl">
          <Toggle
            label="Dev mode"
            hint="Shows ERLE, drop counts, and other internal metrics."
            checked={settings.dev_mode}
            onChange={(v) => update({ dev_mode: v })}
          />
          <Toggle
            label="Snowflake sync"
            hint="Behind a feature flag. Ignored in v1 builds."
            checked={settings.snowflake_sync_enabled}
            onChange={(v) => update({ snowflake_sync_enabled: v })}
          />
        </div>
      </Section>

      <style>{`
        .input {
          background: rgb(38 38 38);
          border: 1px solid rgb(64 64 64);
          border-radius: 6px;
          padding: 6px 10px;
          font-size: 0.875rem;
          color: rgb(245 245 245);
          outline: none;
        }
        .input:focus { border-color: rgb(59 130 246); }
        .btn-primary {
          background: rgb(37 99 235);
          color: white;
          padding: 6px 14px;
          border-radius: 6px;
          font-size: 0.875rem;
        }
        .btn-primary:hover:not(:disabled) { background: rgb(59 130 246); }
        .btn-primary:disabled { opacity: 0.5; }
      `}</style>
    </div>
  );
}

function Section({
  title,
  subtitle,
  children,
}: {
  title: string;
  subtitle?: string;
  children: React.ReactNode;
}) {
  return (
    <section>
      <div className="flex items-baseline justify-between mb-3">
        <h2 className="text-sm font-semibold text-neutral-200">{title}</h2>
        {subtitle && <span className="text-xs text-neutral-500">{subtitle}</span>}
      </div>
      {children}
    </section>
  );
}

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <label className="block">
      <span className="block text-xs text-neutral-500 mb-1">{label}</span>
      {children}
    </label>
  );
}

function Toggle({
  label,
  hint,
  checked,
  onChange,
}: {
  label: string;
  hint?: string;
  checked: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <div className="flex items-start justify-between gap-4">
      <div>
        <div className="text-sm text-neutral-200">{label}</div>
        {hint && <div className="text-xs text-neutral-500 mt-0.5">{hint}</div>}
      </div>
      <button
        onClick={() => onChange(!checked)}
        className={`relative h-5 w-9 rounded-full transition ${
          checked ? 'bg-blue-600' : 'bg-neutral-700'
        }`}
      >
        <span
          className={`absolute top-0.5 h-4 w-4 bg-white rounded-full transition ${
            checked ? 'left-4' : 'left-0.5'
          }`}
        />
      </button>
    </div>
  );
}
