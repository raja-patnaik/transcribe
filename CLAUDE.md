# Meeting Transcribe — Repo Guide for Claude

A Windows desktop app that captures mic + system audio (loopback) separately, applies
echo cancellation, streams both to Azure Speech, and produces a merged diarized
transcript. Tauri v2 shell — Rust backend, React/TypeScript frontend.

The authoritative spec lives in `SPEC.md`. When in doubt, read it; the implementation
should match it exactly. Progress tracking lives in `tracker.md` — update it as work
lands.

## Top-level layout

```
meeting-transcribe/
├── Cargo.toml              # workspace (just src-tauri for now)
├── package.json            # frontend deps + tauri CLI
├── SPEC.md                 # full technical spec (source of truth)
├── tracker.md              # progress tracker — update as work completes
├── src-tauri/              # Rust backend (Tauri host)
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── build.rs
│   └── src/
│       ├── main.rs         # Tauri entry + command registration
│       ├── lib.rs          # module exports
│       ├── commands.rs     # #[tauri::command] functions — only surface to JS
│       ├── config.rs       # settings.json load/save
│       ├── error.rs        # AppError enum
│       ├── dto.rs          # ts-rs-exported DTOs shared with frontend
│       ├── secrets.rs      # Windows credential manager
│       ├── telemetry.rs    # tracing setup
│       ├── audio/          # capture + AEC + resampling
│       ├── stt/            # Azure Speech websocket client, provider trait
│       ├── session/        # lifecycle state machine + transcript aggregator
│       └── storage/        # rusqlite wrapper + schema
└── src/                    # React frontend (Vite)
    ├── App.tsx
    ├── components/         # TranscriptView, RecordButton, StatusBar, dialogs
    ├── stores/             # zustand stores (session, transcript, settings)
    ├── hooks/              # useTauriEvent, useRecording
    ├── lib/                # api.ts (command wrappers), types.ts, format.ts
    └── pages/              # LivePage, HistoryPage, SettingsPage
```

## Architecture at a glance

Audio capture is two parallel cpal streams (mic + system loopback). Both feed a
dedicated AEC thread running WebRTC AEC3 at 10ms cadence. The AEC thread produces
cleaned mic frames and passes reference frames through. Two tokio tasks then stream
each to Azure Speech — mic without diarization (labeled "You"), reference with
diarization (labeled Guest-N). A transcript aggregator merges events by monotonic
offset and emits Tauri events to the webview.

```
cpal mic ──┐
           ├─▶ AEC thread ──▶ cleaned mic ──▶ Azure STT (mic)    ─┐
cpal lb ──┘                └─▶ ref passthru ──▶ Azure STT (ref)  ─┼─▶ aggregator ──▶ Tauri events + SQLite
                                                                  ─┘
```

See `SPEC.md` §4 for the full diagram and §6 for per-module contracts.

## Important conventions

- **Windows-only.** Do not add `#[cfg(unix)]` branches or try to abstract for
  portability. The spec explicitly calls this out as a non-goal.
- **Never panic in the recording path.** Use `Result` everywhere. Background
  threads use `catch_unwind` and transition to an Error state rather than
  crashing the process.
- **No audio ever hits disk** (except the hidden debug-audio dev toggle, which
  auto-prunes after 7 days). Transcripts only.
- **Credentials live in Windows Credential Manager**, never in `settings.json`
  or any checked-in config.
- **DTOs are auto-generated via `ts-rs`.** When you change a `#[derive(TS)]`
  struct in Rust, re-run `cargo test --package meeting-transcribe-app` (or
  whatever the ts-rs export test is called) so `src/lib/types.ts` regenerates.
- **Tauri commands only return `Result<T, String>`** — AppError → `.to_string()`
  at the command boundary. The frontend surfaces these as toasts.
- **No Windows path separators in Bash.** The shell here is MinGW bash on
  Windows; always use forward slashes and `/dev/null` when writing Bash
  commands in this session.

## Implementation order

The spec has a 6-milestone build order in §13. Follow it. Each milestone is
independently demonstrable and gated on a concrete success criterion:

1. Audio capture skeleton — both streams log activity
2. AEC pipeline — karaoke integration test ≥ 15 dB ERLE
3. Azure STT — 5-min meeting produces usable transcript
4. Session lifecycle + storage — start/stop/history from the UI
5. Polished frontend — someone unfamiliar can record end-to-end
6. Release hardening — signed installer, auto-update, QA pass

Update `tracker.md` as each milestone lands.

## Building and running

```bash
pnpm install                # install frontend deps + Tauri CLI
pnpm tauri dev              # dev run (hot-reload frontend, cargo-watch backend)
pnpm tauri build            # MSI + NSIS installers in src-tauri/target/release/bundle/
cargo test --manifest-path src-tauri/Cargo.toml
```

The karaoke integration test needs `tests/fixtures/reference.wav` and
`tests/fixtures/mixed.wav` — see SPEC §11.2. These are checked in once they
exist; until then the test is `#[ignore]`.

## Gotchas (from SPEC §15)

- cpal loopback fails on some Realtek drivers — fall back to the `wasapi` crate
  with explicit `initialize_capture(loopback=true)`. Detect via
  `BuildStreamError` variants; log which path was taken.
- Windows "let apps access your microphone" privacy toggle manifests as an
  opaque cpal error. Detect on startup and show an actionable message.
- Azure diarization speaker IDs are session-stable but not cross-session.
  Persist them as-is alongside the rename mapping; don't try to reconcile.
- Partial results from Azure can arrive every ~100ms — debounce to 200ms
  max UI update rate per stream.
- Clock drift between mic and render clocks is typically fine for v1. Ship
  without drift compensation; revisit in v1.1 if ERLE degrades on long
  sessions.

## Where to look

- Module-level contracts: `SPEC.md` §6
- Tauri command surface: `SPEC.md` §7
- DTO schemas: `SPEC.md` §16
- Error taxonomy: `SPEC.md` §10
- Out-of-scope deferrals: `SPEC.md` §17 (don't implement these without a new spec)
