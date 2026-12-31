import './touch.css';

const STICK_RADIUS = 44;
const DEAD_ZONE = 7;
const AIM_STRIDE = 10;

interface TouchActions {
  dash(): void;
  burst(): void;
  wing(): void;
  overdrive(): void;
  aim(x: number, y: number, fire: boolean): void;
}

function actionButton(label: string, icon: string, trigger: (event?: PointerEvent) => void) {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'touch-action';
  button.innerHTML = `
    <svg viewBox="0 0 64 64" aria-hidden="true">
      <circle cx="32" cy="32" r="30" stroke-width="1.6" pathLength="100"
        stroke-dasharray="100" transform="rotate(-90 32 32)" />
      <g stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round">${icon}</g>
    </svg>
    <span>${label}</span>`;
  button.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    if (!button.disabled) trigger(e);
  });
  // Assistive technology can activate a button without a preceding pointer event.
  button.addEventListener('click', (e) => { if (e.detail === 0) trigger(); });
  const ring = button.querySelector('circle')!;
  let last = -1;
  function setCharge(charge: number): void {
    const progress = Math.floor(charge * 100);
    if (progress === last) return;
    last = progress;
    button.disabled = progress < 100;
    ring.setAttribute('stroke-dashoffset', String(100 - progress));
  }
  setCharge(0);
  return { button, setCharge };
}

/** Drag anywhere to steer. A second finger, or a touch on a reticle, aims immediately. */
export class TouchControls {
  private readonly actions = document.createElement('div');
  private readonly stick = document.createElement('div');
  private readonly knob = document.createElement('div');
  private readonly dash;
  private readonly eye;
  private readonly burst;
  private playing = false;
  private deadeye = false;
  private readonly targets: number[] = [];
  private move: { id: number; x: number; y: number; canTap: boolean } | null = null;
  private aimId: number | null = null;
  private lastTap: { time: number; x: number; y: number } | null = null;
  public active = window.matchMedia('(pointer: coarse)').matches;
  public vector: [number, number] | null = null;

  constructor(target: HTMLElement, private readonly input: TouchActions) {
    this.dash = actionButton('Dash', `
      <path d="M14 27h9m-5-6h9m-9 12h7"/>
      <path d="m26 37 7-10-7-10 20 10z" fill="currentColor" fill-opacity=".3"/>
      <path d="m38 18 13 9-13 9"/>`, input.dash);
    this.eye = actionButton('Dead-eye', `
      <path d="M15 26Q32 6 49 26 32 46 15 26Z"/>
      <path d="m32 20 5 6-5 6-5-6z" fill="currentColor"/>
      <path d="M32 12v5m0 18v5M11 26h7m28 0h7"/>`, (e) => {
      input.overdrive();
      // Let the thumb sweep straight from the button into the arena.
      if (e?.pointerType === 'touch' && !this.aiming) {
        target.setPointerCapture(e.pointerId);
        this.aimId = e.pointerId;
        input.aim(e.clientX, e.clientY, false);
      }
    });
    this.burst = actionButton('Burst', `
      <path d="m32 11 5 10 10 5-10 5-5 10-5-10-10-5 10-5Z" fill="currentColor" fill-opacity=".26"/>
      <path d="m32 20 3 6-3 6-3-6Z" fill="currentColor"/>
      <path d="m18 13 4 4m24-4-4 4M18 39l4-4m24 4-4-4"/>`, input.burst);
    this.burst.button.classList.add('touch-burst');
    const wing = actionButton('Wing', `
      <path d="m11 19 16 5 5-10 5 10 16-5-10 15-11 5-11-5Z" fill="currentColor" fill-opacity=".24"/>
      <path d="m21 26 11 8 11-8M32 20v9"/>`, input.wing);
    wing.button.classList.add('touch-wing');
    wing.setCharge(1);
    this.actions.className = 'touch-actions';
    this.actions.hidden = true;
    this.actions.append(this.eye.button, this.dash.button, this.burst.button, wing.button);
    this.stick.className = 'touch-stick';
    this.stick.hidden = true;
    this.stick.style.width = `${2 * STICK_RADIUS}px`;
    this.stick.append(this.knob);
    document.body.append(this.actions, this.stick);

    window.addEventListener('pointerdown', (e) => this.setDevice(e.pointerType === 'touch'), true);
    target.addEventListener('pointerdown', (e) => {
      if (!this.active || !this.playing) return;
      e.preventDefault();
      target.setPointerCapture(e.pointerId);
      this.start(e);
    });
    target.addEventListener('pointermove', (e) => {
      if (e.pointerId === this.aimId) this.input.aim(e.clientX, e.clientY, false);
      if (e.pointerId === this.move?.id) this.steer(e);
    });
    target.addEventListener('pointerup', (e) => this.release(e, true));
    target.addEventListener('pointercancel', (e) => this.release(e, false));
    target.addEventListener('lostpointercapture', (e) => this.release(e, false));
  }

  public get aiming(): boolean { return this.aimId !== null; }

  public setDevice(touch: boolean): void {
    if (touch === this.active) return;
    this.active = touch;
    if (!touch) this.reset();
    this.actions.hidden = !touch || !this.playing;
  }

  public setPlaying(playing: boolean): void {
    if (playing === this.playing) return;
    this.playing = playing;
    this.actions.hidden = !this.active || !playing;
  }

  public reset(): void {
    this.move = this.aimId = this.vector = this.lastTap = null;
    this.stick.hidden = true;
    this.targets.length = 0;
    this.deadeye = false;
  }

  public update(dashCooldown: number, burstCharge: number, charge: number, deadeye: boolean,
                targets: Float32Array, camX: number, camY: number, arenaRadius: number): void {
    if (this.actions.hidden) return;
    this.deadeye = deadeye;
    this.dash.setCharge(1 - dashCooldown);
    this.burst.setCharge(burstCharge);
    this.eye.setCharge(deadeye ? 0 : charge);
    this.eye.button.classList.toggle('painting', deadeye);

    // Project just the reticles. Use these to choose the gesture only. Rust still
    // resolves every hit at the actual finger position, including moving targets.
    this.targets.length = 0;
    for (let i = 0; i < targets.length; i += AIM_STRIDE) {
      const x = targets[i] - camX;
      const y = targets[i + 1] - camY;
      const angle = Math.hypot(x, y) / arenaRadius;
      if (angle > Math.PI * 0.5) continue;
      const scale = angle < 0.0001 ? 1 : Math.sin(angle) / angle;
      this.targets.push(x * scale + window.innerWidth / 2, y * scale + window.innerHeight / 2,
                        targets[i + 2] + 12);
    }
  }

  private onTarget(x: number, y: number): boolean {
    for (let i = 0; i < this.targets.length; i += 3) {
      if (Math.hypot(x - this.targets[i], y - this.targets[i + 1]) <= this.targets[i + 2]) return true;
    }
    return false;
  }

  private start({ pointerId: id, clientX: x, clientY: y, timeStamp }: PointerEvent): void {
    if (!this.aiming && (this.move || this.deadeye || this.onTarget(x, y))) {
      if (this.move) this.move.canTap = false;
      this.aimId = id;
      this.input.aim(x, y, true);
    } else if (!this.move) {
      const dash = this.lastTap && timeStamp - this.lastTap.time < 300
        && Math.hypot(x - this.lastTap.x, y - this.lastTap.y) < 36;
      if (dash) this.input.dash();
      this.move = { id, x, y, canTap: !dash && !this.aiming };
    }
    this.lastTap = null;
  }

  private steer({ clientX: x, clientY: y }: PointerEvent): void {
    const stick = this.move!;
    const dx = x - stick.x;
    const dy = y - stick.y;
    const len = Math.hypot(dx, dy);
    if (len < DEAD_ZONE && !this.vector) return;
    stick.canTap = false;
    const strength = Math.max(0, Math.min(1, (len - DEAD_ZONE) / (STICK_RADIUS - DEAD_ZONE)));
    const scale = strength / (len || 1);
    this.vector = [dx * scale, dy * scale];
    // Let the origin follow long drags so the player can reverse without backtracking.
    if (len > STICK_RADIUS) {
      stick.x = x - this.vector[0] * STICK_RADIUS;
      stick.y = y - this.vector[1] * STICK_RADIUS;
    }
    this.stick.hidden = false;
    this.stick.style.transform = `translate(${stick.x - STICK_RADIUS}px, ${stick.y - STICK_RADIUS}px)`;
    this.knob.style.transform = `translate(${x - stick.x}px, ${y - stick.y}px)`;
  }

  private release(e: PointerEvent, canFire: boolean): void {
    if (e.pointerId === this.aimId) this.aimId = null;
    if (e.pointerId !== this.move?.id) return;
    if (canFire && this.move.canTap) {
      this.input.aim(e.clientX, e.clientY, true);
      this.lastTap = { time: e.timeStamp, x: e.clientX, y: e.clientY };
    }
    this.move = this.vector = null;
    this.stick.hidden = true;
  }
}
