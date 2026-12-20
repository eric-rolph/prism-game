import type { VisualQuality } from './renderer.js';

export const MAX_SWARM = 5_000_000;
const QUALITY_CAP = { high: MAX_SWARM, balanced: 100_000, reduced: 25_000 };
const OPENING = 2_000;
const MIN_SWARM = 512;

// Don't double two million fighters' worth of resident storage during
// a growth step. Above that point add half a million slots at a time.
export function poolSize(count: number) {
  if (count <= 2 ** 21) return 2 ** Math.ceil(Math.log2(Math.max(8192, count)));
  return Math.min(MAX_SWARM, Math.ceil(count / 500_000) * 500_000);
}

// Game time sets the pressure curve. Classic and Daily reach full strength
// before the victory screen, then resume climbing in Endless.
function population(time: number, rush: boolean) {
  const first = rush ? 45 : 90;
  const last = rush ? 165 : 780;
  if (time < first) return OPENING + (100_000 - OPENING) * time / first;
  if (time < last) return 100_000 + 300_000 * (time - first) / (last - first);
  if (rush || time <= 900) return 400_000;
  if (time <= 1200) return 400_000 + 1_600_000 * ((time - 900) / 300);
  if (time <= 1500) return 2_000_000 + 1_000_000 * ((time - 1200) / 300);
  // Arrive at the ceiling during the fifth duel, leaving a full 30 seconds
  // with the entire front in play before the half-hour mark.
  return 3_000_000 + (MAX_SWARM - 3_000_000) * Math.min(1, (time - 1500) / 270);
}

// Wall time controls the hardware ceiling independently of slow motion.
// Count the submissions still outstanding *before* the current frame.
export class SwarmBudget {
  private active = OPENING;
  private ceiling = MAX_SWARM;
  private healthy = 0;
  private pressured = false;
  private stalls = 0;
  private baseline = 0;
  private seconds = 0;
  private longest = 0;
  private frames = 0;
  private late = 0;
  private queued = 0;

  reset(practice = false) {
    this.active = practice ? 100_000 : OPENING;
    this.ceiling = MAX_SWARM;
    this.healthy = 0;
    this.pressured = false;
    this.stalls = 0;
    this.baseline = 0;
    this.clearWindow();
  }

  private clearWindow() {
    this.seconds = this.longest = this.frames = this.late = this.queued = 0;
  }

  private tune() {
    // One compilation or collection stall shouldn't reset the whole ramp.
    // Still include that frame in the missed-deadline fraction.
    const fps = (this.frames - 1) / (this.seconds - this.longest);
    const late = this.late / this.frames;
    const backlog = this.queued / this.frames;
    const massive = this.active >= 500_000;
    const severe = fps < 45 || backlog > .65;
    // On fast displays the compositor can miss every fifth frame even
    // with a nearly empty arena. Learn that cost ONLY at low population.
    // Don't keep removing fighters for jitter that survives those cuts.
    // Slow frames near 60 Hz and GPU queue pressure always take priority.
    const headroom = fps >= 75 && backlog < .1;
    if (headroom && this.active < 150_000) {
      this.baseline = this.baseline * .5 + Math.min(.18, late) * .5;
    } else if (late < this.baseline) {
      this.baseline *= .96;
    }
    const misses = headroom ? late - this.baseline : late;
    if (fps < 59.25 || misses > .09 || backlog > .25) {
      // Confirm a marginal window. A single burst of pipeline compilation or
      // combat effects at 140 Hz shouldn't set a lasting low population cap.
      if (severe || this.pressured || (massive && misses > .25)) {
        this.ceiling = Math.max(MIN_SWARM, this.active * (severe ? .55 : .85));
      }
      this.pressured = true;
      this.healthy = 0;
    } else if (fps >= 59.5 && misses < .07 && backlog < .2) {
      this.pressured = false;
      // Even a steady 60 Hz display must be able to discover headroom.
      // Require two good windows after a cut before probing above it.
      if (++this.healthy >= 2) {
        // Keep probes proportional even on a GPU limited to a few thousand.
        // Above half a million a rapid rebound can immediately recreate
        // the bottleneck. Probe in smaller steps at these densities.
        const rise = fps >= 105 ? (massive ? .125 : .75) : fps >= 75 ? .08 : .03;
        this.ceiling = Math.min(MAX_SWARM, this.ceiling * (1 + rise));
      }
    } else {
      this.pressured = false;
      this.healthy = 0;
    }
    this.clearWindow();
  }

  sample(dt: number, time: number, rush: boolean, quality: VisualQuality, backlog: number) {
    if (!(dt > 0)) return Math.round(this.active);
    const stall = dt >= .25 || (this.active >= 500_000 && dt >= .065);
    if (stall) {
      // Allow a resume gap and one slow frame to rebuild the scene.
      // Repeated severe stalls need relief before a window fills up.
      if (++this.stalls >= (dt >= .25 ? 2 : 3)) {
        this.active = this.ceiling = Math.max(MIN_SWARM, this.active * .55);
        this.healthy = 0;
        this.pressured = false;
        this.clearWindow();
        return Math.round(this.active);
      }
      if (dt >= .25) return Math.round(this.active);
    } else {
      this.stalls = 0;
    }
    // Bound the influence of a single stall. A sustained run of misses
    // still produces a low rate, even if every frame is slower than 30 Hz.
    const step = Math.min(dt, 1 / 30);
    this.seconds += step;
    this.longest = Math.max(this.longest, step);
    this.frames++;
    if (dt > .018) this.late++;
    if (backlog >= 5) this.queued++;
    if (this.seconds >= (this.active >= 500_000 ? .35 : .75)) this.tune();

    const target = Math.min(this.ceiling, population(time, rush));
    // Slew both ways so a change in load cannot remove an entire wave
    // between two frames. Explicit quality settings are hard limits.
    const amount = (2_500 + this.active * .8) * step;
    this.active += Math.max(-amount, Math.min(amount, target - this.active));
    this.active = Math.min(QUALITY_CAP[quality], this.active);
    return Math.round(this.active);
  }
}
