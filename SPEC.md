# Meeting Transcription Desktop App — Technical Specification

**Version:** 1.0
**Target Platform:** Windows 10 2004+ and Windows 11
**Framework:** Tauri v2 (Rust backend, React/TypeScript frontend)
**Primary STT:** Azure Speech Services (pluggable provider abstraction)

---

## 1. Project Overview

A Windows desktop application that captures and transcribes meeting audio in real time. The app records the user's microphone and the system audio (from Zoom, Teams, Meet, or any meeting app) as **separate streams**, applies acoustic echo cancellation, sends both streams to cloud STT with speaker diarization on the remote-participant stream, and produces a merged transcript with clean speaker attribution.

### 1.1 Core user flow

1. User launches app. On first run, app requests microphone permission (Windows privacy setting check).
2. User clicks "Start Recording" (or uses a global hotkey).
3. App begins capturing mic + loopback simultaneously. AEC runs in real time. Both streams are sent to Azure Speech.
4. Live transcript streams into the UI as partial + final results, with color-coded speaker labels (You / Guest-1 / Guest-2 / …).
5. User clicks "Stop." App finalizes transcription, saves the full transcript locally (and optionally to Snowflake), and presents a post-meeting summary view where users can rename speakers, copy text, or export.

### 1.2 What this spec covers

This is a complete, agent-implementable specification. An engineer or coding agent should be able to read this document and implement the entire app without needing further architectural decisions. Where specific crate versions are given, use them. Where interfaces are specified, implement them exactly. Where behavior is ambiguous, prefer the simpler option and document the choice in a comment.

---

## 2. Goals & Non-Goals

### 2.1 Goals (v1)

- Real-time transcription with < 1 second end-to-end latency for partial results.
- Clean separation of "me" vs "remote participants" via dual-stream capture.
- Speaker diarization within the remote stream (distinguish Guest-1, Guest-2, etc.).
- Echo cancellation so users don't need headphones.
- Local-first storage with optional cloud sync.
- Small installer (< 20 MB), quiet background operation, minimal CPU footprint.

### 2.2 Non-Goals (v1)

- **macOS / Linux support.** Windows-only. Keep code paths Windows-specific; do not prematurely abstract for cross-platform.
- **Per-process audio capture.** Full-system loopback is acceptable for v1. Users will be instructed to mute non-meeting audio.
- **Meeting auto-detection.** User explicitly starts/stops recording.
- **Summarization / action items.** Transcript only in v1. LLM post-processing is a future feature.
- **Multi-device or team sharing.** Single user, single machine.
- **Video capture.** Audio only.

---

*(Full spec body lives in the project README as originally issued. This file is kept as an authoritative reference; refer to CLAUDE.md for navigation and tracker.md for progress.)*

See the original spec issued at project kickoff for §3–§17 — it should be pasted here verbatim before any hand-off. The highlights every implementer needs:

- §3 **Tech stack** — `tauri 2.x`, `cpal 0.15`, `wasapi 0.15`, `aec3` (latest), `rubato 0.15`, `tokio-tungstenite 0.23`, `rusqlite 0.31` bundled, `tracing`, `ts-rs`. Frontend: React 18, Vite, Tailwind 3, Zustand, `@tanstack/react-virtual`.
- §4 **Thread model** — cpal callbacks → crossbeam channels → AEC thread (10ms cadence) → two tokio STT tasks → aggregator → Tauri events + SQLite.
- §6 **Module contracts** — exact public interfaces for `audio::capture`, `audio::aec`, `audio::resample`, `stt::provider`, `stt::azure`, `session::manager`, `session::aggregator`, `storage::sqlite`, `secrets`, `telemetry`.
- §7 **Tauri commands** — `start_session`, `stop_session`, `pause_session`, `resume_session`, `get_session_state`, `list_sessions`, `get_transcript`, `rename_speaker`, `delete_session`, `export_transcript`, `set_azure_credentials`, `has_azure_credentials`, `get_settings`, `update_settings`, `get_metrics`, `check_microphone_permission`, `request_microphone_permission`.
- §8 **Frontend** — three pages (Live / History / Settings), three zustand stores (session / transcript / settings), virtualized TranscriptView, event subscriptions on mount.
- §10 **Error taxonomy** — `AppError` enum with `Capture`, `Aec`, `Stt`, `Storage`, `Config`, `MissingCredentials`, `SessionNotFound`, `InvalidState`, `Internal(anyhow::Error)`.
- §11 **Testing** — unit tests for resampler, aggregator, storage, STT framing. Integration karaoke test at `tests/integration/karaoke_test.rs` with ≥ 10 dB ERLE gate.
- §13 **Milestones** — 6 stages, each demonstrable and gated.
- §15 **Known gotchas** — cpal loopback on Realtek, microphone privacy setting, Azure diarization quirks, partial result flicker.
- §16 **DTOs** — all types derive `ts-rs::TS` and export to the frontend via a test.
- §17 **Out of scope** — no LLM summaries, no Mac/Linux, no per-process capture, no meeting auto-detect.
