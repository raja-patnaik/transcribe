# Meeting Transcribe — Repo Guide for Claude

A Windows desktop app that captures mic + system audio (loopback) separately, applies
echo cancellation, streams both to Azure Speech, and produces a merged diarized
transcript. Electron shell — Node.js (TypeScript) main process, React/TypeScript
renderer.

The authoritative spec lives in `SPEC.md`. When in doubt, read it; the implementation
should match it exactly. Progress tracking lives in `tracker.md` — update it as work
lands.

## Top-level layout

```
meeting-transcribe/
├── package.json            # frontend + Electron deps, scripts, electron-builder config
├── SPEC.md                 # full technical spec (source of truth)
├── tracker.md              # progress tracker — update as work completes
├── electron/               # Electron main process, preload, IPC handlers
│   ├── tsconfig.json
│   ├── main.ts             # BrowserWindow + lifecycle
│   ├── preload.ts          # contextBridge -> window.api
│   ├── events.ts           # broadcast() helper + AppEvent union
│   ├── paths.ts            # %APPDATA% / data dir helpers
│   ├── dto.ts              # shared DTO types (mirrors src/lib/types.ts)
│   └── ipc/
│       ├── index.ts        # ipcMain.handle registration
│       ├── session.ts      # SessionManager (state machine; audio pipeline TODO)
│       ├── storage.ts      # better-sqlite3 wrapper
│       ├── settings.ts     # settings.json load/save
│       ├── secrets.ts      # Electron safeStorage for Azure creds
│       └── exports.ts      # txt/md/json/srt/vtt rendering
└── src/                    # React renderer (Vite)
    ├── App.tsx
    ├── components/         # TranscriptView, RecordButton, StatusBar, dialogs
    ├── stores/             # zustand stores (session, transcript, settings)
    ├── hooks/              # useAppEvent (IPC event subscription)
    ├── lib/                # api.ts (window.api wrapper), types.ts, format.ts,
    │                       # electron.d.ts (window.api typing)
    └── pages/              # LivePage, HistoryPage, SettingsPage
```

## Architecture at a glance

**Renderer** (Chromium): React UI with three pages and three zustand stores.
Talks to the main process exclusively through `window.api.invoke(cmd, args)` and
`window.api.on(event, handler)`, both exposed by `electron/preload.ts` via
`contextBridge`. The renderer never touches Node APIs directly.

**Main** (Node.js): owns SQLite, settings, secrets, exports, and the session
lifecycle. Each IPC command is registered in `electron/ipc/index.ts` and
delegates to a module in `electron/ipc/`. `BrowserWindow.webContents.send` is
the path for transcript/session events going the other way (see
`electron/events.ts`).

```
renderer (React) ──ipc.invoke──▶ main process ──▶ SQLite / settings / safeStorage
       ▲                                │
       └────── webContents.send ◀───────┘   (transcript-partial / -final / session-* / etc.)
```

The audio capture + AEC + Azure STT pipeline is **not yet implemented** for
Electron. See `tracker.md` for the current state and the TODO comment in
`electron/ipc/session.ts` for the rough plan (renderer-side `getUserMedia` /
`getDisplayMedia` + worker-based AEC, or a native node addon, or a Rust
sidecar).

## Important conventions

- **Windows-only.** Do not add platform-fork branches or try to abstract for
  portability. The spec explicitly calls this out as a non-goal.
- **Never crash the renderer or main from the recording path.** Background
  work goes through Promises with proper rejection paths; IPC handlers in
  `electron/ipc/index.ts` re-throw as `Error` so the renderer surface is
  consistent.
- **No audio ever hits disk** (except the hidden debug-audio dev toggle, which
  auto-prunes after 7 days).
- **Credentials live in OS-level encrypted storage** (Electron `safeStorage`
  → DPAPI on Windows / Keychain on macOS), never in `settings.json` or any
  checked-in config.
- **Renderer security:** `contextIsolation: true`, `nodeIntegration: false`.
  All capabilities go through the explicit `window.api` surface in the
  preload. Don't disable these flags.
- **DTO types are hand-mirrored** in `electron/dto.ts` and `src/lib/types.ts`.
  When you change one, change the other.
- **IPC commands return plain values or throw.** The handler wrapper in
  `electron/ipc/index.ts` converts thrown errors to `Error("…")` for the
  renderer; the frontend surfaces these as toasts.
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

Storage, settings, secrets, exports, and the IPC surface from the original
Rust port are already in place on the Electron side. Audio + AEC + STT are
the open work — see `tracker.md`.

## Building and running

```bash
pnpm install                # install deps
pnpm dev                    # vite + electron with hot-reload (vite-plugin-electron)
pnpm build                  # type-check + vite build (renderer only)
pnpm package                # electron-builder → release/ (NSIS + MSI on Windows)
```

The karaoke integration test fixtures live at `tests/fixtures/reference.wav`
and `tests/fixtures/mixed.wav` — see SPEC §11.2. They're checked in once
recorded; the test harness will be added when the AEC pipeline lands.

## Gotchas

- **`better-sqlite3` is a native module.** It needs to be rebuilt against the
  Electron ABI. `electron-builder` does this automatically during packaging,
  and the Vite config marks it as `external` so it isn't bundled. For dev,
  run `pnpm rebuild better-sqlite3` if you see `NODE_MODULE_VERSION` errors.
- **Microphone privacy toggle** on Windows manifests as `getMediaAccessStatus`
  returning `'denied'`. Check on startup and show an actionable message.
- **`safeStorage.isEncryptionAvailable()` can be `false`** on Linux without a
  configured keyring (e.g. headless CI). The secrets module currently throws
  in that case; revisit if we ever support Linux.
- **Azure diarization speaker IDs are session-stable but not cross-session.**
  Persist them as-is alongside the rename mapping; don't try to reconcile.
- **Partial results from Azure** can arrive every ~100ms — debounce to 200ms
  max UI update rate per stream when wiring STT events.

## Where to look

- Module-level contracts: `SPEC.md` §6
- IPC command surface: `SPEC.md` §7 (commands map 1:1 to the original Tauri
  commands; handlers live in `electron/ipc/index.ts`)
- DTO schemas: `SPEC.md` §16, `electron/dto.ts`, `src/lib/types.ts`
- Error taxonomy: `SPEC.md` §10 (the Rust `AppError` enum no longer exists;
  the JS/TS port throws `Error` with the same categories conveyed in the message)
- Out-of-scope deferrals: `SPEC.md` §17 (don't implement these without a new spec)
