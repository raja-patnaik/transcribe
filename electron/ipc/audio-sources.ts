import { desktopCapturer } from 'electron';
import type { AudioSourceDto } from '../dto.js';

export async function listAudioSources(): Promise<AudioSourceDto[]> {
  const sources = await desktopCapturer.getSources({
    types: ['screen'],
    fetchWindowIcons: false,
  });
  return sources.map((s) => ({ id: s.id, name: s.name }));
}
