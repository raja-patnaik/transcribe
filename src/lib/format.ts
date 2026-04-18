export function formatOffset(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}

export function formatDuration(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  if (h > 0) return `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
  return `${m}:${String(s).padStart(2, '0')}`;
}

export function formatDateTime(ms: number): string {
  const d = new Date(ms);
  return d.toLocaleString();
}

// Stable-ish hash for speaker → color index.
export function speakerColorIndex(label: string): number {
  let h = 0;
  for (let i = 0; i < label.length; i++) {
    h = (h * 31 + label.charCodeAt(i)) | 0;
  }
  return Math.abs(h) % 8;
}

export const SPEAKER_COLORS = [
  'text-speaker-1',
  'text-speaker-2',
  'text-speaker-3',
  'text-speaker-4',
  'text-speaker-5',
  'text-speaker-6',
  'text-speaker-7',
  'text-speaker-8',
];

export function speakerColorClass(label: string): string {
  if (label === 'You') return 'text-emerald-300';
  return SPEAKER_COLORS[speakerColorIndex(label)];
}

export function speakerInitials(label: string): string {
  const trimmed = label.trim();
  if (!trimmed) return '?';
  if (trimmed === 'You') return 'Y';
  const guest = trimmed.match(/^Guest[-\s]?(\d+)$/i);
  if (guest) return `G${guest[1]}`;
  const words = trimmed.split(/[\s_-]+/).filter(Boolean);
  if (words.length >= 2) {
    return (words[0][0] + words[words.length - 1][0]).toUpperCase();
  }
  return trimmed.slice(0, 2).toUpperCase();
}
