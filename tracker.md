# Implementation Tracker

Progress against the 6-milestone build order from `SPEC.md` §13. Update this file
as work lands. Keep entries terse — this is a ledger, not a log.

**Legend:** ✅ done · 🟡 in progress · ⬜ not started · 🚫 deferred

---

## Milestone 0 — Scaffolding

- ✅ Repo docs (`CLAUDE.md`, `SPEC.md`, `README.md`, `tracker.md`)
- ✅ Root `package.json` with Tauri CLI, React, Vite, Tailwind, Zustand, lucide-react,
     `@tanstack/react-virtual`, global-shortcut plugin
- ✅ Workspace `Cargo.toml` + `src-tauri/Cargo.toml` with all backend deps pinned to
     spec versions (`tauri 2`, `cpal 0.15`, `wasapi 0.15`, `aec3`, `rubato 0.15`,
     `tokio-tungstenite 0.23`, `rusqlite 0.31 bundled`, `keyring 2`, `tracing`, etc.)
- ✅ `src-tauri/tauri.conf.json`, `build.rs`, `capabilities/default.json`
- ✅ Vite + TS + Tailwind configs (`vite.config.ts`, `tsconfig.json`,
     `tsconfig.node.json`, `postcss.config.js`, `tailwind.config.js`, `index.html`)
- ✅ `.gitignore`
- ⬜ Real app icons (`src-tauri/icons/`) — placeholder README only; replace before
     first signed build

## Milestone 1 — Audio capture skeleton

- ✅ `audio::types` — `AudioChunk`, `AudioFormat`, `StreamKind`, `ProcessedFrame`
- ✅ `audio::capture` — cpal mic + loopback streams via `default_input_device()` /
     `default_output_device()`, `CaptureHandles`, full `CaptureError` variants,
     F32/I16/U16 sample format conversion, drop-count metric (warn every 50 drops)
- ✅ `audio::capture::start_loopback_wasapi_fallback` — stub that returns
     `LoopbackUnsupported`; implementer fills in when a tester hits cpal failure
- ⬜ Manual verification: run app, confirm both streams show RMS activity in logs
- ⬜ Real `wasapi` fallback (only needed if a tester hits a cpal loopback failure)

## Milestone 2 — AEC pipeline + resampling

- ✅ `audio::resample::Resampler48to16` — FftFixedInOut 480→160 chunks, returns `i16`
- ✅ `audio::resample::ResamplerToFortyEight` — upsampler with passthrough for 48k
     native, FftFixedInOut otherwise
- ✅ `audio::resample::downmix_to_mono` — channel average
- ✅ `audio::aec` — dedicated `aec-pipeline` thread, 10ms cadence, render-then-capture
     ordering, 2ms sleep when buffers aren't full, tail-drain on stop
- ✅ `AecMetrics` — ERLE lock, drop counters, QPC drift mutex
- ✅ `AecConfig { enabled }` — passthrough mode wired for headphones users
- ✅ ERLE sample every 1s; warn if < 6 dB for > 10s
- 🟡 **AEC engine is currently a PASSTHROUGH** — the `aec3` crate's real public API
     doesn't match what SPEC §3 described (no `VoipAec3` / `VoipAec3Config` at the
     crate root), so the engine methods are no-ops. See `audio/aec.rs::AecEngine`.
     The surrounding pipeline (10ms frames, resample, ERLE metric wiring) is
     finished — dropping in a real engine only requires swapping three methods.
- ⬜ `tests/fixtures/reference.wav` + `mixed.wav` — need to be recorded and checked in
- 🟡 Karaoke integration test at `src-tauri/tests/karaoke_test.rs` — written but
     `#[ignore]`d until fixtures exist
- ⬜ ERLE ≥ 15 dB gate actually passing

## Milestone 3 — Azure STT

- ✅ `stt::provider` — `SttProvider` trait, `SttStream` handle with `audio_tx`,
     `events_rx`, `shutdown` oneshot
- ✅ `stt::types` — `StreamConfig`, `SpeakerId { You, Guest(u32), Unknown }`,
     `TranscriptEvent`, permissive `parse_guest` for Azure label variants
- ✅ `stt::azure::AzureSttProvider` — token fetcher with 9-minute cache, universal
     websocket v2 endpoint, `speech.config` JSON prefix, binary audio frames with
     `Path:audio`/`Content-Type:audio/x-wav` header, `speech.hypothesis`
     (partials) + `speech.phrase` (finals) parsing, diarization via
     `diarizationEnabled=true` query param and `SpeakerId` JSON field
- ✅ Reconnect-with-buffer — up to 3s of audio held across disconnects; backoff 2s;
     shutdown oneshot breaks out of both connect and run loops
- ⬜ End-to-end test against a real Azure subscription (needs credentials)
- 🟡 Azure `ConversationTranscriber` mode wired: both streams now send
     `speech.context` with `phraseDetection.mode = "Conversation"`; ref stream
     adds `speakerDiarization.mode = "Anonymous"` with a stable `audioSessionId`
     and rolling `audioOffsetMs`. Query param `diarizationEnabled=true` removed
     (silently disabled diarization on current universal/v2). Needs live-service
     verification against real Azure credentials.

## Milestone 4 — Session lifecycle + storage

- ✅ `storage::schema.sql` — sessions, transcript_lines (indexed on session_id +
     offset_ms), speaker_renames, settings; cascade delete on transcript_lines
- ✅ `storage::sqlite::Storage` — r2d2 pool size 4, WAL mode, `create_session`,
     `finalize_session`, `insert_line`, `rename_speaker`, `list_sessions`,
     `get_session`, `get_transcript`, `delete_session`; in-memory test harness
     covers CRUD, cascade delete, speaker rename
- ✅ `session::aggregator` — merges events by offset, per-stream partial slot,
     committed finals sorted, 5s flush timer for retry queue, emits
     `transcript-partial` / `transcript-final` / `transcript-speaker-rename`
- ✅ `session::manager` — state machine (Idle/Starting/Recording/Paused/Stopping),
     starts capture + AEC thread + two STT tasks + aggregator, teardown with 5s
     join timeout, pause/resume via atomic flag, rename_speaker plumbing
- ✅ All 17 Tauri commands from SPEC §7 in `commands.rs`, registered in `lib.rs`
- ✅ `dto` module with `SessionStateDto`, `SessionSummaryDto`, `TranscriptLineDto`,
     `SettingsDto`/`SettingsPatchDto`, `LiveMetricsDto`, `ExportFormat`
- ⬜ End-to-end: start → stop → history → transcript detail round-trip on real hardware
- ⬜ Speaker rename UI flow verified top-to-bottom

## Milestone 5 — Polished frontend

- ✅ Three zustand stores — `session`, `transcript`, `settings`
- ✅ `useTauriEvent` hook — listen/unlisten with cancellation safety
- ✅ Three pages — `LivePage`, `HistoryPage`, `SettingsPage`; left-nav in `App.tsx`
- ✅ `TranscriptView` — `@tanstack/react-virtual` list with auto-scroll-to-bottom
     that pauses when user scrolls up and resumes when they return to bottom
- ✅ `TranscriptLine` — speaker color (stable hash), mono timestamp, copy + rename
     on hover, muted look for partials
- ✅ `RecordButton` — idle / recording (pulsing ring, square stop) / paused, live
     elapsed timer, separate pause toggle
- ✅ `StatusBar` — mic/ref STT connection dots, VU bars, dev-mode-only ERLE + drops
- ✅ `SpeakerRenameDialog` — modal with Enter/Esc shortcuts, updates local state
     and calls backend
- ✅ `SessionList` — rows with export + delete icons on hover
- ✅ Event wiring in `App.tsx` — partial/final/rename/started/ended/error/capture-error
- ⬜ Partial-update debouncer (200ms per stream) — currently unthrottled
- ⬜ Light theme — dark-only right now (Tailwind `darkMode: 'class'` ready)

## Milestone 6 — Release hardening

- ✅ `secrets` — Windows Credential Manager via `keyring` at
     `com.yourorg.meeting-transcribe/azure`, `has_azure_credentials` helper
- ✅ `telemetry` — `tracing-subscriber` with daily rolling file in
     `%APPDATA%\MeetingTranscribe\logs\app.log`, JSON in prod, pretty stderr in debug
- ✅ Microphone permission check + request commands (Windows stub returns true;
     registry-based consent check marked SPEC-TODO for v1.1)
- ✅ Export formats implemented: `txt`, `md`, `json`, `srt`, `vtt`; output to
     `%APPDATA%\MeetingTranscribe\exports\`
- ✅ `docs/qa-checklist.md` — full manual test matrix drafted
- ⬜ Authenticode code signing (`signtool.exe` in `afterBundleCommand`)
- ⬜ Tauri auto-updater wired to release manifest
- ⬜ Manual QA checklist completed once
- ⬜ Installer size < 20 MB verified
- ⬜ 2-hour sustained recording smoke test
- ⬜ Crash recovery — partial sessions marked as crashed on relaunch

---

## Known open questions

- `aec3` crate integration. The published crate's API differs from SPEC §3; the
  dep is currently **removed** from `Cargo.toml` and `audio/aec.rs::AecEngine` is
  a passthrough. Re-add the dep and replace the three engine methods to wire up
  real echo cancellation.
- `CaptureHandles` has `unsafe impl Send + Sync` so it can live inside the
  Tauri-managed `AppState`. cpal marks `Stream` as `!Send` for cross-platform
  safety; on Windows + WASAPI it's fine to drop from another thread. If we ever
  port off Windows, revisit.
- Target Azure region default — left blank; user sets on first run.
- Snowflake sync schema — feature-flagged off in `Cargo.toml` (`snowflake-sync`);
  not wired in v1.
- Auto-update endpoint URL — not in `tauri.conf.json` yet; add before release.
- App icons — using Tauri defaults; replace before shipping.
- Microphone consent registry read — stubbed to always return `true`; real read
  of `HKCU\…\CapabilityAccessManager\ConsentStore\microphone` is still open.
- ts-rs auto-generation — hand-mirrored TypeScript types in `src/lib/types.ts`
  instead, to avoid a codegen step. Update both when DTOs change.
