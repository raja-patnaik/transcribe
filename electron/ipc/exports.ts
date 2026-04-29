import fs from 'node:fs';
import path from 'node:path';
import { exportsDir } from '../paths.js';
import type { ExportFormat } from '../dto.js';
import type { TranscriptLineRow, SessionRow } from './storage.js';

const EXTENSIONS: Record<ExportFormat, string> = {
  txt: 'txt',
  md: 'md',
  json: 'json',
  srt: 'srt',
  vtt: 'vtt',
};

export function exportTranscript(
  session: SessionRow,
  lines: TranscriptLineRow[],
  format: ExportFormat,
): string {
  const content = render(lines, format);
  const dir = exportsDir();
  fs.mkdirSync(dir, { recursive: true });
  const safe = (session.title ?? 'session').replace(/[^a-zA-Z0-9]/g, '_');
  const file = path.join(
    dir,
    `${safe}_${session.started_at}_${session.id.slice(0, 8)}.${EXTENSIONS[format]}`,
  );
  fs.writeFileSync(file, content, 'utf8');
  return file;
}

function render(lines: TranscriptLineRow[], format: ExportFormat): string {
  switch (format) {
    case 'txt':
      return renderTxt(lines);
    case 'md':
      return renderMd(lines);
    case 'json':
      return JSON.stringify(lines, null, 2);
    case 'srt':
      return renderSrt(lines);
    case 'vtt':
      return renderVtt(lines);
  }
}

function fmtTimestamp(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${pad2(m)}:${pad2(s)}`;
}

function renderTxt(lines: TranscriptLineRow[]): string {
  return lines
    .map((l) => `[${fmtTimestamp(l.offset_ms)}] ${l.speaker}: ${l.text}`)
    .join('\n')
    .concat('\n');
}

function renderMd(lines: TranscriptLineRow[]): string {
  let current = '';
  let out = '';
  for (const l of lines) {
    if (l.speaker !== current) {
      current = l.speaker;
      out += `\n## ${l.speaker}\n\n`;
    }
    out += `- _[${fmtTimestamp(l.offset_ms)}]_ ${l.text}\n`;
  }
  return out;
}

function renderSrt(lines: TranscriptLineRow[]): string {
  return lines
    .map((l, i) => {
      const start = srtTs(l.offset_ms);
      const end = srtTs(l.offset_ms + 3000);
      return `${i + 1}\n${start} --> ${end}\n${l.speaker}: ${l.text}\n`;
    })
    .join('\n');
}

function renderVtt(lines: TranscriptLineRow[]): string {
  let out = 'WEBVTT\n\n';
  for (const l of lines) {
    const start = vttTs(l.offset_ms);
    const end = vttTs(l.offset_ms + 3000);
    out += `${start} --> ${end}\n${l.speaker}: ${l.text}\n\n`;
  }
  return out;
}

function srtTs(ms: number): string {
  return baseTs(ms, ',');
}

function vttTs(ms: number): string {
  return baseTs(ms, '.');
}

function baseTs(ms: number, sep: ',' | '.'): string {
  const v = Math.max(0, ms);
  const h = Math.floor(v / 3_600_000);
  const m = Math.floor(v / 60_000) % 60;
  const s = Math.floor(v / 1000) % 60;
  const frac = v % 1000;
  return `${pad2(h)}:${pad2(m)}:${pad2(s)}${sep}${pad3(frac)}`;
}

function pad2(n: number): string {
  return n.toString().padStart(2, '0');
}

function pad3(n: number): string {
  return n.toString().padStart(3, '0');
}
