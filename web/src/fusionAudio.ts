// The four audio event bits follow the rift cues in src/game/constants.rs.
export const FUSION_ATTACKS = 0b1111 << 23;

type Voice = 'sine' | 'triangle' | 'sawtooth' | 'bandpass' | 'lowpass';
const MAX_VOICES = 18;

/** Short, chord-relative signatures routed through the game's shared SFX mix. */
export class FusionAudio {
  private readonly voices = new Map<AudioScheduledSourceNode, GainNode>();
  private readonly ready = [0, 0, 0, 0];
  private nextAccent = 0;
  private side = 1;

  constructor(
    private readonly ctx: BaseAudioContext,
    private readonly bus: AudioNode,
    private readonly noise: AudioBuffer,
    private readonly scale: () => number[],
  ) {}

  // MusicEngine stores pitch classes modulo 12. Lift wrapped notes into
  // ascending order, keeping the root in a useful register for sub impacts.
  private chord(): [number, number, number] {
    const notes = this.scale();
    const root = notes[0];
    const third = notes[2] < root ? notes[2] * 2 : notes[2];
    const fifth = notes[4] < root ? notes[4] * 2 : notes[4];
    const octave = root > 350 ? .5 : 1;
    return [root * octave, third * octave, fifth * octave];
  }

  public attacks(bits: number): void {
    const now = this.ctx.currentTime;
    const [root, , fifth] = this.chord();
    let simultaneous = 0;
    for (let id = 0; id < 4; id++) {
      if (!(bits & (1 << (23 + id))) || this.ready[id] > now) continue;
      // Leave room for a kill accent even when all four weapons fire together.
      if (this.voices.size > MAX_VOICES - 6) break;
      this.ready[id] = now + .19;
      this.signature(id, now + .022 * simultaneous, root, fifth, 1 / Math.sqrt(1 + simultaneous));
      simultaneous++;
    }
  }

  private signature(id: number, t: number, root: number, fifth: number, level: number): void {
    const pan = this.side *= -1;
    switch (id) {
      case 0: // Thunderhead. A brittle electric snap splits into two ice chimes.
        this.voice(t, 'bandpass', 6800, 980, .15, level * .17);
        this.voice(t, 'triangle', fifth * 6, root * 2, .09, level * .063, .48 * pan);
        this.voice(t + .044, 'sine', fifth * 4.02, fifth * 4, .31, level * .051, -.48 * pan);
        break;
      case 1: // Razor Orbit. Two opposing saw sweeps whip past in stereo.
        this.voice(t, 'sawtooth', root * .65, fifth * 1.6, .2, level * .066, -.63 * pan, .058);
        this.voice(t + .057, 'sawtooth', fifth * 1.6, root * .75, .24, level * .063, .63 * pan, .036);
        this.voice(t + .072, 'bandpass', 1200, 4900, .12, level * .095);
        break;
      case 2: // Sunfall. Incoming whistle, then a bass impact with a hot noise tail.
        this.voice(t, 'triangle', root * 4, root * .5, .17, level * .088, pan * .18, .055);
        this.voice(t + .084, 'sine', root, root / 5, .38, level * .22);
        this.voice(t + .084, 'lowpass', 5300, 120, .36, level * .21);
        break;
      case 3: // Eventide. Swell inward, then release the low pulse.
        this.voice(t, 'bandpass', 180, 2150, .21, level * .15, 0, .145);
        this.voice(t, 'triangle', fifth * .3, fifth, .24, level * .079, .27 * pan, .145);
        this.voice(t + .15, 'sine', root * .55, root * .25, .44, level * .21);
        break;
    }
  }

  public unlock(id: number, tier: number): void {
    const t = this.ctx.currentTime;
    const [root, third, fifth] = this.chord();
    this.signature(id, t, root, fifth, .75);
    const notes = [root, third, fifth, root * 2, fifth * 2];
    for (let i = 0; i < 2 + tier; i++) {
      const pitch = notes[i] * 2;
      this.voice(t + .095 + i * .065, 'sine', pitch * 1.018, pitch, .56, .102, .34 * (i % 2 ? -1 : 1));
    }
  }

  public convergence(pair: number[]): void {
    const t = this.ctx.currentTime;
    const [root, third, fifth] = this.chord();
    pair.forEach((id, i) => this.signature(id, t + i * .078, root, fifth, .69));
    if (pair.length === 4) {
      // Follow the inward spiral with a chord on the last impact.
      this.voice(t, 'triangle', root * .5, fifth * 2, .86, .1, 0, .66);
      this.voice(t + .9, 'sine', root, root / 6, .57, .26);
      this.voice(t + .9, 'triangle', third * 2, third * 2, .57, .084, -.56);
      this.voice(t + .9, 'triangle', fifth * 2, fifth * 2, .57, .084, .56);
    }
  }

  public burst(tier: number): void {
    const t = this.ctx.currentTime;
    if (t < this.nextAccent) return;
    this.nextAccent = t + .09;
    const [root, third, fifth] = this.chord();
    const pitch = [root, third, fifth, root * 2, fifth * 2][tier - 1];
    this.voice(t, 'sine', root * .8, root * .25, .15 + .04 * tier, .09 + .017 * tier);
    this.voice(t, 'triangle', pitch * 1.15, pitch, .23, .073);
    if (tier >= 3) this.voice(t + .048, 'sine', pitch * 2, pitch * 2, .37, .061);
  }

  private voice(t: number, type: Voice, start: number, end: number, duration: number,
                volume: number, pan = 0, attack = .004): void {
    if (this.voices.size >= MAX_VOICES) return;
    const ctx = this.ctx;
    const gain = ctx.createGain();
    let src: AudioScheduledSourceNode;
    let frequency: AudioParam;
    if (type === 'bandpass' || type === 'lowpass') {
      const sample = ctx.createBufferSource();
      sample.buffer = this.noise;
      const filter = ctx.createBiquadFilter();
      filter.type = type;
      filter.Q.value = 1.9;
      sample.connect(filter).connect(gain);
      frequency = filter.frequency;
      src = sample;
    } else {
      const osc = ctx.createOscillator();
      osc.type = type;
      if (type === 'sawtooth') {
        const filter = ctx.createBiquadFilter();
        filter.frequency.value = 2250;
        osc.connect(filter).connect(gain);
      } else osc.connect(gain);
      frequency = osc.frequency;
      src = osc;
    }
    frequency.setValueAtTime(start, t);
    frequency.exponentialRampToValueAtTime(end, t + duration * .7);
    gain.gain.value = 0;
    gain.gain.setValueAtTime(0, t);
    gain.gain.linearRampToValueAtTime(volume, t + attack);
    gain.gain.exponentialRampToValueAtTime(.0001, t + duration);
    if (pan) {
      const panner = ctx.createStereoPanner();
      panner.pan.value = pan;
      gain.connect(panner).connect(this.bus);
    } else gain.connect(this.bus);
    this.voices.set(src, gain);
    src.onended = () => this.voices.delete(src);
    src.start(t);
    src.stop(t + duration + .005);
  }

  public stop(): void {
    const t = this.ctx.currentTime;
    for (const [src, gain] of this.voices) {
      gain.gain.cancelScheduledValues(t);
      gain.gain.setTargetAtTime(0, t, .005);
      src.stop(t + .025);
    }
    this.ready.fill(0);
    this.nextAccent = 0;
  }
}
