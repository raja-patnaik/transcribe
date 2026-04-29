import * as SpeechSDK from 'microsoft-cognitiveservices-speech-sdk';
import { api } from '../lib/api';
import { useTranscriptStore } from '../stores/transcript';
import { useMetricsStore } from '../stores/metrics';
import type { StreamKind, TranscriptLine } from '../lib/types';
import type { PcmFrame } from './pipeline';

interface StreamRunner {
  pushStream: SpeechSDK.PushAudioInputStream;
  recognizer: SpeechSDK.SpeechRecognizer | SpeechSDK.ConversationTranscriber;
  stop: () => Promise<void>;
}

interface SttContext {
  sessionId: string;
  startedAt: number;
  language: string;
}

class SttManager {
  private mic: StreamRunner | null = null;
  private ref: StreamRunner | null = null;
  private context: SttContext | null = null;

  async start(ctx: SttContext): Promise<void> {
    this.context = ctx;

    const { token, region } = await api.getAzureToken();

    this.mic = await this.openStream({
      kind: 'mic',
      token,
      region,
      language: ctx.language,
      diarization: false,
    });
    useMetricsStore.getState().setSttConnected('mic', true);

    this.ref = await this.openStream({
      kind: 'ref',
      token,
      region,
      language: ctx.language,
      diarization: true,
    });
    useMetricsStore.getState().setSttConnected('ref', true);
  }

  async stop(): Promise<void> {
    const tasks: Promise<void>[] = [];
    if (this.mic) tasks.push(this.mic.stop());
    if (this.ref) tasks.push(this.ref.stop());
    await Promise.allSettled(tasks);
    this.mic = null;
    this.ref = null;
    this.context = null;
    const m = useMetricsStore.getState();
    m.setSttConnected('mic', false);
    m.setSttConnected('ref', false);
  }

  pushFrame(frame: PcmFrame): void {
    const runner = frame.stream === 'mic' ? this.mic : this.ref;
    if (!runner) return;
    const buf = frame.pcm.buffer.slice(
      frame.pcm.byteOffset,
      frame.pcm.byteOffset + frame.pcm.byteLength,
    );
    runner.pushStream.write(buf as ArrayBuffer);
  }

  private async openStream(opts: {
    kind: StreamKind;
    token: string;
    region: string;
    language: string;
    diarization: boolean;
  }): Promise<StreamRunner> {
    const speechConfig = SpeechSDK.SpeechConfig.fromAuthorizationToken(opts.token, opts.region);
    speechConfig.speechRecognitionLanguage = opts.language;
    speechConfig.outputFormat = SpeechSDK.OutputFormat.Detailed;

    const format = SpeechSDK.AudioStreamFormat.getWaveFormatPCM(16000, 16, 1);
    const pushStream = SpeechSDK.AudioInputStream.createPushStream(format);
    const audioConfig = SpeechSDK.AudioConfig.fromStreamInput(pushStream);

    if (opts.diarization) {
      const transcriber = new SpeechSDK.ConversationTranscriber(speechConfig, audioConfig);
      this.attachConversationHandlers(transcriber, opts.kind);
      await new Promise<void>((resolve, reject) => {
        transcriber.startTranscribingAsync(
          () => resolve(),
          (err) => reject(new Error(err)),
        );
      });
      return {
        pushStream,
        recognizer: transcriber,
        stop: () =>
          new Promise<void>((resolve) => {
            transcriber.stopTranscribingAsync(
              () => {
                pushStream.close();
                transcriber.close();
                resolve();
              },
              () => {
                pushStream.close();
                transcriber.close();
                resolve();
              },
            );
          }),
      };
    }

    const recognizer = new SpeechSDK.SpeechRecognizer(speechConfig, audioConfig);
    this.attachRecognizerHandlers(recognizer, opts.kind);
    await new Promise<void>((resolve, reject) => {
      recognizer.startContinuousRecognitionAsync(
        () => resolve(),
        (err) => reject(new Error(err)),
      );
    });
    return {
      pushStream,
      recognizer,
      stop: () =>
        new Promise<void>((resolve) => {
          recognizer.stopContinuousRecognitionAsync(
            () => {
              pushStream.close();
              recognizer.close();
              resolve();
            },
            () => {
              pushStream.close();
              recognizer.close();
              resolve();
            },
          );
        }),
    };
  }

  private attachRecognizerHandlers(recognizer: SpeechSDK.SpeechRecognizer, kind: StreamKind): void {
    recognizer.recognizing = (_s, e) => {
      this.handlePartial(kind, e.result.text, 'You');
    };
    recognizer.recognized = (_s, e) => {
      if (e.result.reason === SpeechSDK.ResultReason.RecognizedSpeech) {
        this.handleFinal(kind, e.result, 'You');
      }
    };
    recognizer.canceled = (_s, e) => {
      if (e.reason === SpeechSDK.CancellationReason.Error) {
        useMetricsStore.getState().setSttConnected(kind, false);
        console.error(`[stt:${kind}] canceled`, e.errorDetails);
      }
    };
    recognizer.sessionStopped = () => {
      useMetricsStore.getState().setSttConnected(kind, false);
    };
  }

  private attachConversationHandlers(
    transcriber: SpeechSDK.ConversationTranscriber,
    kind: StreamKind,
  ): void {
    transcriber.transcribing = (_s, e) => {
      const speaker = formatGuest(e.result.speakerId);
      this.handlePartial(kind, e.result.text, speaker);
    };
    transcriber.transcribed = (_s, e) => {
      if (e.result.reason === SpeechSDK.ResultReason.RecognizedSpeech) {
        const speaker = formatGuest(e.result.speakerId);
        this.handleFinal(kind, e.result, speaker);
      }
    };
    transcriber.canceled = (_s, e) => {
      if (e.reason === SpeechSDK.CancellationReason.Error) {
        useMetricsStore.getState().setSttConnected(kind, false);
        console.error(`[stt:${kind}] canceled`, e.errorDetails);
      }
    };
    transcriber.sessionStopped = () => {
      useMetricsStore.getState().setSttConnected(kind, false);
    };
  }

  private handlePartial(kind: StreamKind, text: string, speaker: string): void {
    if (!this.context || !text) return;
    const offsetMs = Date.now() - this.context.startedAt;
    useTranscriptStore.getState().setPartial(kind, {
      id: `partial-${kind}`,
      stream: kind,
      speaker,
      text,
      offsetMs,
      confidence: null,
      isPartial: true,
    });
  }

  private handleFinal(
    kind: StreamKind,
    result: SpeechSDK.SpeechRecognitionResult | SpeechSDK.ConversationTranscriptionResult,
    speaker: string,
  ): void {
    if (!this.context || !result.text) return;
    const offsetMs = Date.now() - this.context.startedAt;
    const id = result.resultId ?? `${this.context.sessionId}-${offsetMs}-${kind}`;
    const line: TranscriptLine = {
      id,
      stream: kind,
      speaker,
      text: result.text,
      offsetMs,
      confidence: extractConfidence(result),
      isPartial: false,
    };
    useTranscriptStore.getState().addFinal(line);

    api
      .appendTranscriptLine({
        id,
        session_id: this.context.sessionId,
        offset_ms: offsetMs,
        stream: kind,
        speaker,
        text: result.text,
        confidence: line.confidence,
      })
      .catch((err) => console.error(`[stt:${kind}] persist failed`, err));
  }
}

function formatGuest(speakerId: string | undefined): string {
  if (!speakerId || speakerId === 'Unknown') return 'Guest';
  const match = /(\d+)/.exec(speakerId);
  if (match) return `Guest-${match[1]}`;
  return speakerId;
}

function extractConfidence(
  result: SpeechSDK.SpeechRecognitionResult | SpeechSDK.ConversationTranscriptionResult,
): number | null {
  const json = result.properties?.getProperty(SpeechSDK.PropertyId.SpeechServiceResponse_JsonResult);
  if (!json) return null;
  try {
    const parsed = JSON.parse(json);
    const best = parsed?.NBest?.[0];
    return typeof best?.Confidence === 'number' ? best.Confidence : null;
  } catch {
    return null;
  }
}

export const sttManager = new SttManager();
