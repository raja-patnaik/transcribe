# Test fixtures

These files drive the karaoke AEC regression test at
`tests/integration/karaoke.test.ts` (added once the Electron AEC pipeline
lands — see `tracker.md` Milestone 2). Record them once, commit them, and
update any time the AEC configuration changes.

## `reference.wav`
A 30-second 48kHz mono reference track. Anything conversational works — a
podcast excerpt is fine. This is what the render stream will play during a
test session.

## `mixed.wav`
A 48kHz mono recording of a person speaking while `reference.wav` plays
through physical speakers in the room. Both the voice and the echo of the
reference track end up in this file. This is the "mic" input the AEC
pipeline has to clean.

## How to produce the fixtures

1. Play `reference.wav` on speakers.
2. Record a mic capture of you talking over it into `mixed.wav`.
3. Keep both files at 48kHz mono f32 PCM so the test can load them without
   resampling.

Until these files exist, the integration test is marked `#[ignore]`. Remove
the ignore attribute once they land.
