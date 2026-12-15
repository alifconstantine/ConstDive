import { api } from '@/shared/ipc'

const WORKLET_CODE = `
class ConstDivePcmProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.buf = [];
    this.chunkSamples = Math.max(160, Math.round(sampleRate / 50)); // 20ms
  }
  process(inputs) {
    const input = inputs[0];
    if (!input || !input[0]) return true;
    const ch = input[0];
    for (let i = 0; i < ch.length; i++) {
      this.buf.push(ch[i]);
      if (this.buf.length >= this.chunkSamples) {
        const out = new Int16Array(this.chunkSamples);
        let sumSq = 0;
        for (let j = 0; j < this.chunkSamples; j++) {
          const s = Math.max(-1, Math.min(1, this.buf[j]));
          sumSq += s * s;
          out[j] = s < 0 ? s * 0x8000 : s * 0x7fff;
        }
        const rms = Math.sqrt(sumSq / this.chunkSamples);
        this.port.postMessage({ pcm: out.buffer, rms }, [out.buffer]);
        this.buf.length = 0;
      }
    }
    return true;
  }
}
registerProcessor('constdive-pcm', ConstDivePcmProcessor);
`

function int16ToBase64(buf: ArrayBuffer): string {
  const bytes = new Uint8Array(buf)
  let binary = ''
  const chunk = 0x8000
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk))
  }
  return btoa(binary)
}

function base64ToInt16(b64: string): Int16Array {
  const binary = atob(b64)
  const bytes = new Uint8Array(binary.length)
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i)
  }
  return new Int16Array(bytes.buffer)
}

export class VoiceEngine {
  private micCtx: AudioContext | null = null
  private micStream: MediaStream | null = null
  private workletNode: AudioWorkletNode | null = null
  private outCtx: AudioContext | null = null
  private outSources = new Set<AudioBufferSourceNode>()
  private nextPlayTime = 0
  private smoothedLevel = 0
  private active = false

  async startMic(
    sampleRate: number,
    onLevel: (level: number) => void,
  ): Promise<void> {
    if (this.active) return
    this.active = true
    try {
      const stream = await navigator.mediaDevices.getUserMedia({
        audio: {
          channelCount: 1,
          echoCancellation: true,
          noiseSuppression: true,
          autoGainControl: true,
        },
        video: false,
      })
      const ctx = new AudioContext({ sampleRate })
      const blob = new Blob([WORKLET_CODE], { type: 'application/javascript' })
      const url = URL.createObjectURL(blob)
      await ctx.audioWorklet.addModule(url)
      URL.revokeObjectURL(url)

      const src = ctx.createMediaStreamSource(stream)
      const node = new AudioWorkletNode(ctx, 'constdive-pcm')
      node.port.onmessage = (ev: MessageEvent<{ pcm: ArrayBuffer; rms: number }>) => {
        if (!this.active) return
        const raw = Math.min(1, ev.data.rms * 4.5)
        // 40ms attack / 180ms release smoothing (from Freefall AudioLevel)
        const coeff = raw > this.smoothedLevel ? 0.45 : 0.12
        this.smoothedLevel = this.smoothedLevel + (raw - this.smoothedLevel) * coeff
        onLevel(this.smoothedLevel)
        void api.pushAudioChunk(int16ToBase64(ev.data.pcm), ctx.sampleRate, ev.data.rms)
      }
      src.connect(node)

      this.micStream = stream
      this.micCtx = ctx
      this.workletNode = node
    } catch (err) {
      this.active = false
      throw err
    }
  }

  stopMic(): void {
    this.active = false
    this.smoothedLevel = 0
    if (this.workletNode) {
      this.workletNode.port.onmessage = null
      this.workletNode.disconnect()
      this.workletNode = null
    }
    if (this.micStream) {
      for (const track of this.micStream.getTracks()) track.stop()
      this.micStream = null
    }
    if (this.micCtx) {
      void this.micCtx.close()
      this.micCtx = null
    }
  }

  enqueueVoiceOut(pcmBase64: string, sampleRate: number): void {
    if (!this.outCtx || this.outCtx.state === 'closed') {
      this.outCtx = new AudioContext({ sampleRate })
      this.nextPlayTime = this.outCtx.currentTime
    }
    const ctx = this.outCtx
    const pcm = base64ToInt16(pcmBase64)
    if (pcm.length === 0) return

    const buffer = ctx.createBuffer(1, pcm.length, sampleRate)
    const ch = buffer.getChannelData(0)
    for (let i = 0; i < pcm.length; i++) {
      ch[i] = pcm[i] / 0x8000
    }

    const src = ctx.createBufferSource()
    src.buffer = buffer
    src.connect(ctx.destination)
    const startAt = Math.max(ctx.currentTime + 0.01, this.nextPlayTime)
    src.start(startAt)
    this.nextPlayTime = startAt + buffer.duration
    this.outSources.add(src)
    src.onended = () => {
      this.outSources.delete(src)
    }
  }

  /** Instant audio barge-in flush (<5ms) */
  flushVoiceOut(): void {
    for (const src of this.outSources) {
      try {
        src.stop()
        src.disconnect()
      } catch {
        // already stopped
      }
    }
    this.outSources.clear()
    if (this.outCtx) {
      this.nextPlayTime = this.outCtx.currentTime
    }
  }
}
