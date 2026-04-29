import * as storage from './storage.js';
import type { TranscriptLineDto } from '../dto.js';

export function appendTranscriptLine(line: TranscriptLineDto): void {
  storage.insertLine({
    id: line.id,
    session_id: line.session_id,
    offset_ms: line.offset_ms,
    stream: line.stream,
    speaker: line.speaker,
    text: line.text,
    confidence: line.confidence,
  });
}
