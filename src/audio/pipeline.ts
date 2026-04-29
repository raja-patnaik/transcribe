import { openMicStream, openSystemStream, stopStream } from './capture';
import type { StreamKind } from '../lib/types';

const WORKLET_URL = '/aec-worklet.js';

export interface PcmFrame {
  stream: StreamKind;
  pcm: Int16Array;
  levelDb: number;
  erleDb: number;
}

export type FrameListener = (frame: PcmFrame) => void;

class AudioPipeline {
  private ctx: AudioContext | null = null;
  private node: AudioWorkletNode | null = null;
  private micStream: MediaStream | null = null;
  private refStream: MediaStream | null = null;
  private micSource: MediaStreamAudioSourceNode | null = null;
  private refSource: MediaStreamAudioSourceNode | null = null;
  private listeners = new Set<FrameListener>();
  private muted = false;

  isRunning(): boolean {
    return this.ctx !== null;
  }

  async start(): Promise<void> {
    if (this.ctx) return;

    this.micStream = await openMicStream();
    this.refStream = await openSystemStream();

    this.ctx = new AudioContext({ sampleRate: 48000, latencyHint: 'interactive' });
    await this.ctx.audioWorklet.addModule(WORKLET_URL);

    this.node = new AudioWorkletNode(this.ctx, 'aec-processor', {
      numberOfInputs: 2,
      numberOfOutputs: 0,
      channelCount: 1,
      channelCountMode: 'explicit',
      channelInterpretation: 'discrete',
    });

    this.node.port.onmessage = (e: MessageEvent) => {
      if (this.muted) return;
      const data = e.data;
      if (data?.type === 'frame') {
        const frame: PcmFrame = {
          stream: data.stream,
          pcm: data.pcm,
          levelDb: data.levelDb,
          erleDb: data.erleDb,
        };
        for (const listener of this.listeners) listener(frame);
      }
    };

    this.micSource = this.ctx.createMediaStreamSource(this.micStream);
    this.refSource = this.ctx.createMediaStreamSource(this.refStream);
    this.micSource.connect(this.node, 0, 0);
    this.refSource.connect(this.node, 0, 1);
  }

  async stop(): Promise<void> {
    this.muted = false;
    this.listeners.clear();

    this.micSource?.disconnect();
    this.refSource?.disconnect();
    this.node?.disconnect();
    this.node = null;
    this.micSource = null;
    this.refSource = null;

    stopStream(this.micStream);
    stopStream(this.refStream);
    this.micStream = null;
    this.refStream = null;

    if (this.ctx) {
      await this.ctx.close();
      this.ctx = null;
    }
  }

  setMuted(muted: boolean): void {
    this.muted = muted;
  }

  onFrame(listener: FrameListener): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }
}

export const audioPipeline = new AudioPipeline();
