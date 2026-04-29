// AudioWorklet processor: takes mic + ref at 48 kHz, downsamples to 16 kHz Int16
// mono, posts 10 ms frames to the main thread.
//
// AEC stage is currently a passthrough — `cleanedMic = mic`. To enable real AEC,
// instantiate a wasm AEC3 module here (e.g. webrtc-audio-processing compiled to
// wasm), feed mic + ref samples per frame, and replace `processed = source` in
// emitFrame() with the AEC output. ERLE should be computed and reported.

const SOURCE_RATE = 48000;
const TARGET_RATE = 16000;
const FRAME_MS = 10;
const SOURCE_FRAME = (SOURCE_RATE * FRAME_MS) / 1000; // 480
const TARGET_FRAME = (TARGET_RATE * FRAME_MS) / 1000; // 160
const DECIMATION = SOURCE_FRAME / TARGET_FRAME; // 3

class AecProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.micBuf = new Float32Array(SOURCE_FRAME);
    this.refBuf = new Float32Array(SOURCE_FRAME);
    this.micFill = 0;
    this.refFill = 0;
  }

  process(inputs) {
    const mic = inputs[0] && inputs[0][0];
    const ref = inputs[1] && inputs[1][0];

    if (mic) this.feed(mic, 'mic');
    if (ref) this.feed(ref, 'ref');

    return true;
  }

  feed(input, kind) {
    const buf = kind === 'mic' ? this.micBuf : this.refBuf;
    let fill = kind === 'mic' ? this.micFill : this.refFill;

    let i = 0;
    while (i < input.length) {
      const room = SOURCE_FRAME - fill;
      const take = Math.min(room, input.length - i);
      buf.set(input.subarray(i, i + take), fill);
      fill += take;
      i += take;
      if (fill === SOURCE_FRAME) {
        this.emitFrame(kind, buf);
        fill = 0;
      }
    }

    if (kind === 'mic') this.micFill = fill;
    else this.refFill = fill;
  }

  emitFrame(stream, source) {
    // SPEC-TODO: wire wasm AEC3 here. For mic frames, run AEC against the most
    // recent ref frame; for ref frames, passthrough. Currently passthrough.
    const processed = source;

    const pcm = new Int16Array(TARGET_FRAME);
    for (let n = 0; n < TARGET_FRAME; n++) {
      let acc = 0;
      const base = n * DECIMATION;
      for (let k = 0; k < DECIMATION; k++) acc += processed[base + k];
      const avg = acc / DECIMATION;
      const clamped = Math.max(-1, Math.min(1, avg));
      pcm[n] = clamped < 0 ? Math.round(clamped * 0x8000) : Math.round(clamped * 0x7fff);
    }

    let sumSq = 0;
    for (let i = 0; i < processed.length; i++) sumSq += processed[i] * processed[i];
    const rms = Math.sqrt(sumSq / processed.length);
    const levelDb = rms > 0 ? 20 * Math.log10(rms) : -120;

    this.port.postMessage(
      { type: 'frame', stream, pcm, levelDb, erleDb: 0 },
      [pcm.buffer],
    );
  }
}

registerProcessor('aec-processor', AecProcessor);
