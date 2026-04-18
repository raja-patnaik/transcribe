import { useEffect, useState } from 'react';
import { Mic, History, Settings } from 'lucide-react';

import { LivePage } from './pages/LivePage';
import { HistoryPage } from './pages/HistoryPage';
import { SettingsPage } from './pages/SettingsPage';
import { StatusBar } from './components/StatusBar';
import { PostRecordingSpeakerDialog } from './components/PostRecordingSpeakerDialog';

import { useTauriEvent } from './hooks/useTauriEvent';
import { useSessionStore } from './stores/session';
import { useTranscriptStore } from './stores/transcript';
import { useSettingsStore } from './stores/settings';
import type {
  FinalEvent,
  PartialEvent,
  RenameEvent,
  SessionEndedEvent,
  SessionErrorEvent,
  SessionStartedEvent,
} from './lib/types';

type Tab = 'live' | 'history' | 'settings';

export default function App() {
  const [tab, setTab] = useState<Tab>('live');
  const [toast, setToast] = useState<string | null>(null);
  const [namingPrompt, setNamingPrompt] = useState<{
    sessionId: string;
    speakers: string[];
  } | null>(null);

  const setPartial = useTranscriptStore((s) => s.setPartial);
  const addFinal = useTranscriptStore((s) => s.addFinal);
  const clearPartial = useTranscriptStore((s) => s.clearPartial);
  const renameSpeaker = useTranscriptStore((s) => s.renameSpeaker);

  const sessionRefresh = useSessionStore((s) => s.refresh);
  const settingsLoad = useSettingsStore((s) => s.load);

  useEffect(() => {
    (async () => {
      await sessionRefresh();
      await settingsLoad();
      if (!useSettingsStore.getState().hasAzure) {
        setTab('settings');
      }
    })();
  }, [sessionRefresh, settingsLoad]);

  useTauriEvent<PartialEvent>('transcript-partial', (p) => {
    setPartial(p.stream, {
      id: `partial-${p.stream}`,
      stream: p.stream,
      speaker: p.speaker,
      text: p.text,
      offsetMs: p.offset_ms,
      confidence: null,
      isPartial: true,
    });
  });

  useTauriEvent<FinalEvent>('transcript-final', (p) => {
    addFinal({
      id: p.id,
      stream: p.stream,
      speaker: p.speaker,
      text: p.text,
      offsetMs: p.offset_ms,
      confidence: p.confidence,
      isPartial: false,
    });
    clearPartial(p.stream);
  });

  useTauriEvent<RenameEvent>('transcript-speaker-rename', (p) => {
    renameSpeaker(p.old, p.new);
  });

  useTauriEvent<SessionStartedEvent>('session-started', (p) => {
    useSessionStore.setState({
      state: 'recording',
      sessionId: p.session_id,
      startedAt: p.started_at,
      title: p.title,
    });
    useTranscriptStore.getState().clear();
    setTab('live');
  });

  useTauriEvent<SessionEndedEvent>('session-ended', (p) => {
    const lines = useTranscriptStore.getState().lines;
    const uniqueSpeakers = Array.from(new Set(lines.map((l) => l.speaker)));
    useSessionStore.setState({
      state: 'idle',
      sessionId: null,
      startedAt: null,
      title: null,
    });
    if (uniqueSpeakers.length >= 2) {
      setNamingPrompt({ sessionId: p.session_id, speakers: uniqueSpeakers });
    } else {
      setTab('history');
    }
  });

  useTauriEvent<SessionErrorEvent>('session-error', (p) => {
    setToast(p.message);
    window.setTimeout(() => setToast(null), 6000);
  });

  useTauriEvent<{ message: string }>('capture-error', (p) => {
    setToast(`Audio capture error: ${p.message}`);
    window.setTimeout(() => setToast(null), 6000);
  });

  return (
    <div className="h-full flex bg-neutral-950 text-neutral-100">
      <nav className="w-48 border-r border-neutral-800 flex flex-col">
        <div className="px-4 py-5 border-b border-neutral-800">
          <div className="text-sm font-semibold">Meeting Transcribe</div>
          <div className="text-[10px] uppercase tracking-wide text-neutral-500 mt-0.5">
            v0.1.0
          </div>
        </div>
        <NavItem tab="live" icon={<Mic className="h-4 w-4" />} label="Live" current={tab} onClick={setTab} />
        <NavItem tab="history" icon={<History className="h-4 w-4" />} label="History" current={tab} onClick={setTab} />
        <NavItem tab="settings" icon={<Settings className="h-4 w-4" />} label="Settings" current={tab} onClick={setTab} />
      </nav>
      <main className="flex-1 flex flex-col min-h-0">
        {tab === 'live' && <LivePage />}
        {tab === 'history' && <HistoryPage />}
        {tab === 'settings' && <SettingsPage />}
        <StatusBar />
      </main>
      {toast && (
        <div className="fixed bottom-12 right-4 bg-red-900/90 border border-red-700 text-red-50 text-sm px-4 py-2 rounded shadow-lg max-w-sm">
          {toast}
        </div>
      )}
      <PostRecordingSpeakerDialog
        sessionId={namingPrompt?.sessionId ?? null}
        speakers={namingPrompt?.speakers ?? []}
        onClose={() => {
          setNamingPrompt(null);
          setTab('history');
        }}
      />
    </div>
  );
}

function NavItem({
  tab,
  icon,
  label,
  current,
  onClick,
}: {
  tab: Tab;
  icon: React.ReactNode;
  label: string;
  current: Tab;
  onClick: (t: Tab) => void;
}) {
  const active = tab === current;
  return (
    <button
      onClick={() => onClick(tab)}
      className={`px-4 py-2.5 flex items-center gap-2.5 text-sm transition ${
        active
          ? 'bg-neutral-900 text-neutral-100 border-l-2 border-blue-500'
          : 'text-neutral-400 hover:text-neutral-100 hover:bg-neutral-900/50 border-l-2 border-transparent'
      }`}
    >
      {icon}
      {label}
    </button>
  );
}
