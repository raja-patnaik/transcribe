# Meeting Transcribe

Windows desktop app for real-time meeting transcription. Captures mic and system
audio as separate streams, runs echo cancellation, and streams both to Azure Speech
with speaker diarization on the remote side.

Tauri v2 shell — Rust backend, React + TypeScript frontend.

See [`SPEC.md`](./SPEC.md) for the authoritative spec, [`CLAUDE.md`](./CLAUDE.md)
for navigation, and [`tracker.md`](./tracker.md) for progress.

## Quick start

```bash
pnpm install
pnpm tauri dev
```

For release builds:

```bash
pnpm tauri build
```

MSI and NSIS installers land in `src-tauri/target/release/bundle/`.

## Testing

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

The karaoke AEC integration test is `#[ignore]`d until `tests/fixtures/reference.wav`
and `mixed.wav` are recorded and checked in — see `tests/fixtures/README.md`.

## Requirements

- Windows 10 2004+ or Windows 11
- Rust 1.77+
- Node.js 20+
- pnpm 9+
- An Azure Speech subscription (key + region) — configured in Settings on first run.
