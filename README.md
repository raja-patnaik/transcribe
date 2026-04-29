# Meeting Transcribe

Windows desktop app for real-time meeting transcription. Captures mic and system
audio as separate streams, runs echo cancellation, and streams both to Azure Speech
with speaker diarization on the remote side.

Electron shell — Node.js (TypeScript) main process, React + TypeScript renderer.

See [`SPEC.md`](./SPEC.md) for the authoritative spec, [`CLAUDE.md`](./CLAUDE.md)
for navigation, and [`tracker.md`](./tracker.md) for progress.

## Quick start

```bash
pnpm install
pnpm dev
```

`pnpm dev` runs Vite for the renderer and Electron with hot-reload for the main
and preload processes (via `vite-plugin-electron`).

For release builds:

```bash
pnpm package
```

NSIS and MSI installers land in `release/`.

## Requirements

- Windows 10 2004+ or Windows 11
- Node.js 20+
- pnpm 9+
- An Azure Speech subscription (key + region) — configured in Settings on first run.

## Project layout

- `src/` — React renderer (Vite)
- `electron/` — Electron main + preload + IPC handlers (TypeScript)
- `electron/ipc/` — backend modules: `storage` (better-sqlite3), `settings`
  (JSON file), `secrets` (Electron `safeStorage`), `exports`, `session`
- `tests/fixtures/` — AEC karaoke test fixtures (used once the audio pipeline
  lands; see `SPEC.md` §11)

## Status

This branch is the Electron port of the Tauri/Rust prototype. Storage,
settings, secrets, and transcript exports are wired end-to-end. The audio
capture + AEC + Azure STT pipeline still needs to be re-implemented for the
Node/Electron environment — see `tracker.md` for the current state.
