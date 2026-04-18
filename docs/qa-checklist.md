# Manual QA checklist

Run this before every release. Mark each box with initials and date.

## Audio device matrices

Record a 2-minute sample with each of the following setups. Confirm:
- Transcription appears within 1s of speech.
- Speaker labels are stable (You vs Guest-N).
- No echo audible in the cleaned mic stream (listen to dev-mode dump).
- ERLE ≥ 15 dB after 30s.

- [ ] Built-in mic + built-in speakers
- [ ] USB headset (single device)
- [ ] Bluetooth headset (single device)
- [ ] External USB mic + built-in speakers
- [ ] Built-in mic + external Bluetooth speakers
- [ ] External USB mic + external USB speakers

## Stability

- [ ] 30-minute sustained recording — frame drops stay at 0, CPU < 8% of a core
- [ ] 2-hour sustained recording — no leaks, memory stays < 200 MB
- [ ] Network interruption (disable Wi-Fi 10s, re-enable) — transcript resumes within 2s
- [ ] App killed via Task Manager mid-session — SQLite remains consistent on relaunch,
      session shows as crashed

## Real meeting integration

- [ ] Zoom — host + 2 guests — clear diarization
- [ ] Microsoft Teams — same
- [ ] Google Meet — same

## UI

- [ ] Record button state transitions correctly (idle → recording → paused → stopped)
- [ ] Transcript auto-scrolls; user scroll-up pauses auto-scroll; scrolling back
      down resumes it
- [ ] Speaker rename persists across app restart
- [ ] Export to each format (txt / md / json / srt / vtt) opens in a sensible app
- [ ] Dark theme renders cleanly; light theme (when added) also legible
- [ ] Global hotkey starts/stops recording from anywhere

## Settings

- [ ] Azure credentials save to Windows Credential Manager and survive app restart
- [ ] Invalid Azure credentials surface a clear error on first STT attempt
- [ ] Language change takes effect on next recording start
- [ ] AEC off → headphones mode passes mic through untouched

## Installer

- [ ] MSI installer < 20 MB
- [ ] Install on a clean Windows 11 VM succeeds with no external dependencies
- [ ] First run opens Settings (no credentials) or Live (with credentials) as spec'd
- [ ] Uninstall preserves `%APPDATA%\MeetingTranscribe\` by default
- [ ] Uninstall with "remove user data" checkbox removes the data dir
