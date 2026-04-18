import { useState } from 'react';
import { RecordButton } from '../components/RecordButton';
import { TranscriptView } from '../components/TranscriptView';
import { SpeakerRenameDialog } from '../components/SpeakerRenameDialog';

export function LivePage() {
  const [renaming, setRenaming] = useState<string | null>(null);

  return (
    <div className="flex-1 flex flex-col min-h-0">
      <div className="px-6 py-5 border-b border-neutral-800 flex items-center justify-between">
        <div>
          <h1 className="text-lg font-semibold">Live</h1>
          <p className="text-xs text-neutral-500">
            Capture mic and system audio, diarize remote speakers, transcribe in real time.
          </p>
        </div>
        <RecordButton />
      </div>
      <TranscriptView onRenameSpeaker={(from) => setRenaming(from)} />
      <SpeakerRenameDialog from={renaming} onClose={() => setRenaming(null)} />
    </div>
  );
}
