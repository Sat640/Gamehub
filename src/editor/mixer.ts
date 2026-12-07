// Spielt die Tonspuren eines Clips getrennt über die Web Audio API ab,
// jede mit eigener Lautstärke, Stumm-Schaltung und Bass/Höhen-Regler.
// Das Video ist der Taktgeber: Der Ton wird bei Bedarf neu angesetzt.

export interface TrackMix {
  volume: number; // 0..2
  muted: boolean;
  bass: number; // dB -12..12
  treble: number; // dB -12..12
}

interface Chain {
  bass: BiquadFilterNode;
  treble: BiquadFilterNode;
  gain: GainNode;
}

export class MixPlayer {
  ctx = new AudioContext({ latencyHint: "interactive" });
  buffers: AudioBuffer[] = [];
  private chains: Chain[] = [];
  private sources: AudioBufferSourceNode[] = [];
  private startCtx = 0;
  private startPos = 0;
  playing = false;

  async load(urls: string[]) {
    this.buffers = await Promise.all(
      urls.map(async (u) => {
        const res = await fetch(u);
        if (!res.ok) throw new Error(`Tonspur konnte nicht geladen werden (${res.status})`);
        return this.ctx.decodeAudioData(await res.arrayBuffer());
      }),
    );
    this.chains = this.buffers.map(() => {
      const bass = this.ctx.createBiquadFilter();
      bass.type = "lowshelf";
      bass.frequency.value = 110;
      const treble = this.ctx.createBiquadFilter();
      treble.type = "highshelf";
      treble.frequency.value = 5000;
      const gain = this.ctx.createGain();
      bass.connect(treble).connect(gain).connect(this.ctx.destination);
      return { bass, treble, gain };
    });
  }

  setMix(i: number, m: TrackMix) {
    const c = this.chains[i];
    if (!c) return;
    const t = this.ctx.currentTime;
    c.gain.gain.setTargetAtTime(m.muted ? 0 : m.volume, t, 0.015);
    c.bass.gain.setTargetAtTime(m.bass, t, 0.015);
    c.treble.gain.setTargetAtTime(m.treble, t, 0.015);
  }

  play(pos: number) {
    this.stopSources();
    void this.ctx.resume();
    const when = this.ctx.currentTime + 0.01;
    this.sources = this.buffers.map((b, i) => {
      const src = this.ctx.createBufferSource();
      src.buffer = b;
      src.connect(this.chains[i].bass);
      src.start(when, Math.max(0, Math.min(pos, b.duration)));
      return src;
    });
    this.startCtx = when;
    this.startPos = pos;
    this.playing = true;
  }

  stop() {
    this.stopSources();
    this.playing = false;
  }

  private stopSources() {
    for (const s of this.sources) {
      try {
        s.stop();
        s.disconnect();
      } catch {
        /* schon gestoppt */
      }
    }
    this.sources = [];
  }

  position() {
    return this.playing ? this.startPos + (this.ctx.currentTime - this.startCtx) : this.startPos;
  }

  close() {
    this.stop();
    void this.ctx.close();
  }
}

/** Spitzenwerte für die Wellenform (Werte 0..1) */
export function computePeaks(buf: AudioBuffer, buckets: number): Float32Array {
  const out = new Float32Array(buckets);
  const chans = Array.from({ length: buf.numberOfChannels }, (_, c) => buf.getChannelData(c));
  const len = buf.length;
  const step = len / buckets;
  for (let b = 0; b < buckets; b++) {
    const from = Math.floor(b * step);
    const to = Math.min(len, Math.floor((b + 1) * step));
    let max = 0;
    // Bei langen Spuren nicht jedes Sample anschauen
    const stride = Math.max(1, Math.floor((to - from) / 400));
    for (let i = from; i < to; i += stride) {
      for (const ch of chans) {
        const v = Math.abs(ch[i]);
        if (v > max) max = v;
      }
    }
    out[b] = max;
  }
  return out;
}
