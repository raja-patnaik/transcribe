# Implementation Tracker

Progress against the 6-milestone build order from `SPEC.md` §13. Update this file
as work lands. Keep entries terse — this is a ledger, not a log.

**Legend:** ✅ done · 🟡 in progress · ⬜ not started · 🚫 deferred

> **Status note:** the original Tauri/Rust port (Milestones 1–6 below) shipped
> a working storage + IPC + UI surface and a partially-built audio/AEC/STT
> stack. This branch (`claude/convert-tauri-to-electron-nts7u`) replaces the
> Tauri shell with Electron. Storage, settings, secrets, exports, IPC surface,
> and the React UI are carried over and working; the audio capture, AEC, and
> Azure STT pipeline have **not** been ported yet — they need a fresh
> implementation under Electron (see Milestones 1–3, marked ⬜).

---

## Milestone 0 — Scaffolding

- ✅ Repo docs (`CLAUDE.md`, `SPEC.md`, `README.md`, `tracker.md`) — updated
     for Electron
- ✅ Root `package.json` with Electron + electron-builder + better-sqlite3 +
     vite-plugin-electron, plus React, Vite, Tailwind, Zustand, lucide-react,
     `@tanstack/react-virtual`
- ✅ `electron/` tree: `main.ts`, `preload.ts`, `events.ts`, `paths.ts`,
     `dto.ts`, `tsconfig.json`, and `ipc/` (index, session, storage, settings,
     secrets, exports)
- ✅ `vite.config.ts` with `vite-plugin-electron/simple` wiring main + preload
- ✅ Vite + TS + Tailwind configs
     (`tsconfig.json`, `tsconfig.node.json`, `electron/tsconfig.json`,
     `postcss.config.js`, `tailwind.config.js`, `index.html`)
- ✅ `.gitignore`
- ⬜ Real app icons — placeholder only; replace before first signed build
- ⬜ `pnpm install` + smoke run on a real Windows box (this branch hasn't
     been booted yet)

## Milestone 1 — Audio capture skeleton (Electron)

- ⬜ Pick the capture path. Options:
     1. Renderer-side `navigator.mediaDevices.getUserMedia({audio:true})` for
        the mic + `getDisplayMedia({audio:true})` for system audio. Pure JS;
        loopback support varies by Windows driver.
     2. Native node addon (`naudiodon` / `node-portaudio`) running in main or
        a worker thread.
     3. Rust sidecar binary spawned by Electron (reuses the cpal/wasapi work
        from the Tauri port).
- ⬜ `audio/types.ts` — `AudioChunk`, `AudioFormat`, `StreamKind`,
     `ProcessedFrame`
- ⬜ `audio/capture.ts` — start/stop both streams, emit `capture-error` on
     failure, drop-count metric (warn every 50 drops)
- ⬜ Manual verification: run app, confirm both streams show RMS activity in
     logs

## Milestone 2 — AEC pipeline + resampling (Electron)

- ⬜ Resampler (48k ↔ 16k) — likely via `AudioWorklet` + a Wasm resampler if
     in renderer, or a native binding if in main
- ⬜ AEC engine — WebRTC AEC3 via `@webrtc-aec3` Wasm binding or equivalent;
     dedicated worker/thread, 10ms cadence, render-then-capture ordering
- ⬜ ERLE metric exposed via `get_metrics`; warn if < 6 dB for > 10s
- ⬜ `tests/fixtures/reference.wav` + `mixed.wav` — need to be recorded and
     checked in
- ⬜ Karaoke integration test at `tests/integration/karaoke.test.ts`
- ⬜ ERLE ≥ 15 dB gate actually passing

## Milestone 3 — Azure STT (Electron)

- ⬜ `stt/provider.ts` — `SttProvider` interface, `SttStream` handle with
     `audioTx`, `eventsRx`, `shutdown` signal
- ⬜ `stt/types.ts` — `StreamConfig`, `SpeakerId`, `TranscriptEvent`,
     permissive `parseGuest` for Azure label variants
- ⬜ `stt/azure.ts` — `AzureSttProvider` over `ws`, token fetcher with
     9-minute cache, universal websocket v2 endpoint, `speech.config` JSON
     prefix, binary audio frames with `Path:audio` /
     `Content-Type:audio/x-wav` header, `speech.hypothesis` + `speech.phrase`
     parsing, diarization via `speech.context` JSON
- ⬜ Reconnect-with-buffer — up to 3s of audio held across disconnects
- ⬜ End-to-end test against a real Azure subscription (needs credentials)

## Milestone 4 — Session lifecycle + storage

- ✅ `electron/ipc/storage.ts` — `better-sqlite3` wrapper, WAL mode, foreign
     keys ON, schema embedded as a string (matches the original SQL: sessions,
     transcript_lines indexed on session_id+offset_ms, speaker_renames cascade
     on session delete)
- ✅ `electron/ipc/session.ts` — state machine
     (`Idle`/`Starting`/`Recording`/`Paused`/`Stopping`),
     `start`/`stop`/`pause`/`resume` plumbed through to storage and event
     broadcast. **Audio + AEC + STT not wired yet — sessions persist but
     produce no transcript lines.**
- ✅ All 17 IPC handlers from SPEC §7 in `electron/ipc/index.ts`, registered
     in main on `app.whenReady()`
- ✅ `electron/dto.ts` mirrors `src/lib/types.ts`
- ✅ Session aggregator — there is no separate Rust-style aggregator; the
     STT clients (when wired) will push events directly to `broadcast()` in
     `electron/events.ts`, which calls `webContents.send`
- ⬜ End-to-end: start → stop → history → transcript detail round-trip on real
     hardware (blocked on Milestones 1–3)
- 🟡 Speaker rename UI flow — frontend wired, backend persists; round-trip
     untested without real transcripts

## Milestone 5 — Polished frontend

- ✅ Three zustand stores — `session`, `transcript`, `settings` (unchanged
     from Tauri version)
- ✅ `useAppEvent` hook — replaces `useTauriEvent`; subscribes via
     `window.api.on(...)`
- ✅ Three pages — `LivePage`, `HistoryPage`, `SettingsPage`; left-nav in
     `App.tsx`
- ✅ `TranscriptView` — virtualized list with auto-scroll-to-bottom that
     pauses when user scrolls up
- ✅ `TranscriptLine` — speaker color, copy + rename hover actions, muted
     look for partials
- ✅ `RecordButton` — idle / recording / paused states, live elapsed timer,
     separate pause toggle
- ✅ `StatusBar` — STT connection dots, VU bars, dev-mode-only ERLE + drops
- ✅ `SpeakerRenameDialog`, `PostRecordingSpeakerDialog`, `SessionList`
- ✅ Event wiring in `App.tsx` — partial/final/rename/started/ended/error/
     capture-error
- ⬜ Partial-update debouncer (200ms per stream) — currently unthrottled
- ⬜ Light theme — dark-only right now (Tailwind `darkMode: 'class'` ready)

## Milestone 6 — Release hardening

- ✅ `electron/ipc/secrets.ts` — Electron `safeStorage` (DPAPI on Windows)
     for Azure key + region, encrypted blob in the user's config dir
- ⬜ Telemetry — `pino` or `electron-log` daily-rolling file in
     `app.getPath('logs')`; not wired yet
- 🟡 Microphone permission check — `systemPreferences.getMediaAccessStatus`
     wired through `check_microphone_permission` /
     `request_microphone_permission`. macOS gets `askForMediaAccess`; Windows
     returns the registry-backed status string.
- ✅ Export formats implemented: `txt`, `md`, `json`, `srt`, `vtt`; output to
     `app.getPath('appData')/MeetingTranscribe/exports/`
- ✅ `docs/qa-checklist.md` — drafted for the Tauri build; needs a once-over
     for Electron-specific cases (DPAPI / better-sqlite3 rebuilds)
- ⬜ Authenticode code signing (electron-builder `signtoolOptions`)
- ⬜ electron-updater wired to a release feed
- ⬜ Manual QA checklist completed once
- ⬜ Installer size verified (Electron baselines around 80 MB, well above
     the original < 20 MB target — note this in any release plan)
- ⬜ 2-hour sustained recording smoke test
- ⬜ Crash recovery — partial sessions marked as crashed on relaunch

---

## Known open questions

- **Audio capture path on Windows.** Pick one of the three options listed in
  Milestone 1 before any further work; the choice cascades into AEC and STT
  threading.
- **AEC engine.** WebRTC AEC3 has no first-class JS binding; either compile
  the C++ to Wasm or fall back to `getUserMedia({audio:{echoCancellation:true}})`
  Chromium-built-in AEC. The latter is "free" but loses the karaoke ERLE
  guarantee.
- **STT in main vs. worker.** Websocket pings + ~16kbps audio per stream is
  light; running both Azure clients in main is fine. Move to a worker thread
  if event-loop jitter starts impacting UI responsiveness.
- **Installer size.** Electron's ~80 MB baseline blows past the original
  <20 MB target. Either accept the size, swap to a smaller shell (Wails,
  Neutralino) before shipping, or revisit the cross-platform requirement.
- **Snowflake sync schema.** Same status as before — feature-flagged off.
- **App icons.** Using Electron defaults; replace before shipping.
- **Microphone consent registry read on Windows.** `systemPreferences.getMediaAccessStatus`
  covers most cases; revisit if testers report false positives.
- **DTO codegen.** Hand-mirrored between `electron/dto.ts` and
  `src/lib/types.ts`. Update both when DTOs change.
