// Unified Input Controller for Prism:
//   - Keyboard (WASD/Arrows move, Space/Shift dash)
//   - Mouse FPS Aim-Trainer Layer (cursor aims focal reticle, LMB snap-flick / hold-track, RMB dash)
//   - Twin-Stick Gamepad (Left stick/D-pad move, Right stick aims reticle, RT/RB fire/track, A/LT dash, Start pause)
//   - Touch (floating stick, direct aim, dash and Dead-Eye)

import { TouchControls } from './touch.js';

export type ModalGamepadAction = 'prev' | 'next' | 'confirm' | 'reroll' | 'skip' | 'focus' | null;

const STICK_DEADZONE = 0.16;

export interface AimInputState {
  offsetX: number; // px offset from viewport center
  offsetY: number;
  active: boolean;
  clicked: boolean;
  held: boolean;
}

export class Input {
  private keys = new Set<string>();
  private readonly touch: TouchControls;
  private playing = false;
  private dashPending = false;
  private burstPending = false;
  private wingPending = false;
  private overdrivePending = false;
  private pausePending = false;

  // Mouse & Right-Stick Aim Reticle state (viewport-center relative).
  private aimX = 0;
  private aimY = 0;
  private aimActive = false;
  private aimUsingMouse = false;
  private mouseDown = false;
  private aimClickPending = false;

  // Gamepad live state + edge detection.
  private padVec: [number, number] = [0, 0];
  private padConnected = false;
  private padFireHeld = false;
  private prevPadDash = false;
  private prevPadOverdrive = false;
  private prevPadFire = false;
  private prevPadPause = false;
  private prevPadLeft = false;
  private prevPadRight = false;
  private prevPadConfirm = false;
  private prevPadReroll = false;
  private prevPadSkip = false;
  private prevPadFocus = false;
  private modalActionQueue: ModalGamepadAction[] = [];

  constructor(target: HTMLElement) {
    this.touch = new TouchControls(target, {
      dash: () => { this.dashPending = true; },
      burst: () => { this.burstPending = true; },
      wing: () => this.requestWing(),
      overdrive: () => { this.overdrivePending = true; },
      aim: (x, y, fire) => {
        this.aimX = x - window.innerWidth * 0.5;
        this.aimY = y - window.innerHeight * 0.5;
        this.aimUsingMouse = false;
        if (fire) this.aimClickPending = true;
      },
    });

    window.addEventListener('keydown', (e) => {
      const targetEl = e.target as HTMLElement | null;
      if (targetEl?.matches('input, textarea, select, [contenteditable]')) return;
      if (targetEl?.closest('button') && (e.code === 'Space' || e.code === 'Enter')) return;
      this.touch.setDevice(false);
      if (!this.playing) return;
      this.keys.add(e.code);
      if (e.code === 'Space' || e.code === 'ShiftLeft' || e.code === 'ShiftRight') {
        this.dashPending = true;
      }
      if (e.code === 'KeyC' && !e.repeat) this.requestWing();
      if (e.code === 'KeyE' && !e.repeat) this.burstPending = true;
      if (e.code === 'KeyQ') {
        this.overdrivePending = true;
      }
      if (
        e.code === 'ArrowUp' ||
        e.code === 'ArrowDown' ||
        e.code === 'ArrowLeft' ||
        e.code === 'ArrowRight' ||
        e.code === 'Space'
      ) {
        e.preventDefault();
      }
    });

    window.addEventListener('keyup', (e) => {
      this.keys.delete(e.code);
    });

    window.addEventListener('blur', () => this.clearKeys());
    document.addEventListener('visibilitychange', () => {
      if (document.hidden) this.clearKeys();
    });

    // Pointer events avoid synthetic mouse events after a tap. Chording the
    // second mouse button while tracking sends pointermove, not pointerdown.
    const mouse = (e: PointerEvent): void => {
      if (e.pointerType === 'touch') return;
      this.touch.setDevice(false);
      this.aimX = e.clientX - window.innerWidth * 0.5;
      this.aimY = e.clientY - window.innerHeight * 0.5;
      this.aimActive = true;
      this.aimUsingMouse = true;
      if (!(e.buttons & 1)) this.mouseDown = false;
      if (!this.playing || e.target !== target) return;
      if (e.button === 0 && (e.buttons & 1)) {
        this.mouseDown = true;
        this.aimClickPending = true;
      } else if (e.button === 2 && (e.buttons & 2)) {
        // RMB activates Prismatic Dead-Eye Overdrive when 100% charged, else triggers Phase Dash!
        this.overdrivePending = true;
      }
    };
    window.addEventListener('pointermove', mouse);
    target.addEventListener('pointerdown', mouse);
    window.addEventListener('pointerup', mouse);
    window.addEventListener('pointercancel', (e) => {
      if (e.pointerType !== 'touch') this.mouseDown = false;
    });

    target.addEventListener('contextmenu', (e) => {
      e.preventDefault();
    });
  }

  public setPlaying(playing: boolean): void {
    if (this.playing === playing) return;
    this.playing = playing;
    if (!playing) this.clearKeys();
    this.touch.setPlaying(playing);
  }

  public usingTouch(): boolean {
    return this.touch.active;
  }

  public updateTouch(dashCooldown: number, burstCharge: number, charge: number, deadeye: boolean,
                     targets: Float32Array, camX: number, camY: number, arenaRadius: number): void {
    this.touch.update(dashCooldown, burstCharge, charge, deadeye, targets, camX, camY, arenaRadius);
  }

  /** Poll connected standard gamepads once per animation frame (supports Twin-Stick aiming!). */
  public pollGamepad(modalOpen: boolean, dt = 1 / 60): void {
    if (typeof navigator === 'undefined' || !navigator.getGamepads) return;
    const pads = navigator.getGamepads();
    let pad: Gamepad | null = null;
    for (let i = 0; i < pads.length; i++) {
      const p = pads[i];
      if (p && p.connected) {
        pad = p;
        break;
      }
    }

    if (!pad) {
      this.padConnected = false;
      this.padVec = [0, 0];
      this.padFireHeld = false;
      return;
    }
    this.padConnected = true;

    // Left stick + D-pad movement.
    let ax = pad.axes[0] ?? 0;
    let ay = pad.axes[1] ?? 0;
    const mag = Math.hypot(ax, ay);
    if (mag < STICK_DEADZONE) {
      ax = 0;
      ay = 0;
    } else {
      const rescaled = Math.min(1, (mag - STICK_DEADZONE) / (1 - STICK_DEADZONE));
      ax = (ax / mag) * rescaled;
      ay = (ay / mag) * rescaled;
    }

    const dUp = Boolean(pad.buttons[12]?.pressed);
    const dDown = Boolean(pad.buttons[13]?.pressed);
    const dLeft = Boolean(pad.buttons[14]?.pressed);
    const dRight = Boolean(pad.buttons[15]?.pressed);
    if (dLeft) ax = -1;
    if (dRight) ax = 1;
    if (dUp) ay = -1;
    if (dDown) ay = 1;
    this.padVec = [ax, ay];

    // Right stick steers the Aim-Trainer Focal Reticle smoothly!
    const rx = pad.axes[2] ?? 0;
    const ry = pad.axes[3] ?? 0;
    const rMag = Math.hypot(rx, ry);
    if (rMag > STICK_DEADZONE) {
      const rescaled = Math.min(1, (rMag - STICK_DEADZONE) / (1 - STICK_DEADZONE));
      const speed = 560 * dt;
      this.aimX += (rx / rMag) * rescaled * speed;
      this.aimY += (ry / rMag) * rescaled * speed;
      const maxX = window.innerWidth * 0.45;
      const maxY = window.innerHeight * 0.45;
      this.aimX = Math.max(-maxX, Math.min(maxX, this.aimX));
      this.aimY = Math.max(-maxY, Math.min(maxY, this.aimY));
      this.aimActive = true;
      this.aimUsingMouse = false;
    }

    const btnA = Boolean(pad.buttons[0]?.pressed);
    const btnB = Boolean(pad.buttons[1]?.pressed);
    const btnX = Boolean(pad.buttons[2]?.pressed);
    const btnY = Boolean(pad.buttons[3]?.pressed);
    const btnLB = Boolean(pad.buttons[4]?.pressed);
    const btnRB = Boolean(pad.buttons[5]?.pressed);
    const btnLT = (pad.buttons[6]?.value ?? 0) > 0.45;
    const btnRT = (pad.buttons[7]?.value ?? 0) > 0.45;
    const btnStart = Boolean(pad.buttons[9]?.pressed);
    if (ax || ay || rMag > STICK_DEADZONE || btnA || btnB || btnX || btnY || btnLB || btnRB || btnLT || btnRT || btnStart) {
      this.touch.setDevice(false);
    }

    if (btnStart && !this.prevPadPause) {
      this.pausePending = true;
    }
    this.prevPadPause = btnStart;

    if (modalOpen) {
      const goLeft = dLeft || btnLB || ax < -0.65;
      const goRight = dRight || btnRB || ax > 0.65;
      if (goLeft && !this.prevPadLeft) this.modalActionQueue.push('prev');
      if (goRight && !this.prevPadRight) this.modalActionQueue.push('next');
      if (btnA && !this.prevPadConfirm) this.modalActionQueue.push('confirm');
      if (btnY && !this.prevPadReroll) this.modalActionQueue.push('reroll');
      if (btnX && !this.prevPadFocus) this.modalActionQueue.push('focus');
      if (btnB && !this.prevPadSkip) this.modalActionQueue.push('skip');
      this.prevPadLeft = goLeft;
      this.prevPadRight = goRight;
      this.prevPadConfirm = btnA;
      this.prevPadReroll = btnY;
      this.prevPadSkip = btnB;
      this.prevPadFocus = btnX;
      this.prevPadDash = btnA || btnLT;
      this.prevPadFire = btnRT || btnRB;
      this.padFireHeld = false;
    } else {
      // A or LT dashes; LB activates Dead-Eye Overdrive; RT or RB fires/tracks Precision Lance!
      // Share the Y edge with reroll so closing a draft with Y held cannot cast.
      if (btnX && !this.prevPadFocus) this.requestWing();
      if (this.playing && btnY && !this.prevPadReroll) this.burstPending = true;
      const dashNow = btnA || btnLT;
      if (dashNow && !this.prevPadDash) {
        this.dashPending = true;
      }
      this.prevPadDash = dashNow;

      if (btnLB && !this.prevPadOverdrive) {
        this.overdrivePending = true;
      }
      this.prevPadOverdrive = btnLB;

      const fireNow = btnRT || btnRB;
      if (fireNow && !this.prevPadFire) {
        this.aimClickPending = true;
        this.aimActive = true;
      }
      this.padFireHeld = fireNow;
      this.prevPadFire = fireNow;

      this.prevPadLeft = false;
      this.prevPadRight = false;
      this.prevPadConfirm = btnA;
      this.prevPadReroll = btnY;
      this.prevPadSkip = btnB;
      this.prevPadFocus = btnX;
    }
  }

  public hasGamepad(): boolean {
    return this.padConnected;
  }

  public isMouseAiming(): boolean {
    return !this.touch.active && this.aimActive && this.aimUsingMouse;
  }

  public consumeAim(): AimInputState {
    const clicked = this.aimClickPending;
    this.aimClickPending = false;
    return {
      offsetX: this.aimX,
      offsetY: this.aimY,
      active: this.touch.active ? this.touch.aiming || clicked : this.aimActive,
      clicked,
      held: this.touch.aiming || this.mouseDown || this.padFireHeld,
    };
  }

  public peekAimOffset(): [number, number] {
    return [this.aimX, this.aimY];
  }

  public requestWing(): void {
    if (this.playing) this.wingPending = true;
  }

  public consumeWing(): boolean {
    const pressed = this.wingPending;
    this.wingPending = false;
    return pressed;
  }

  public consumeBurst(): boolean {
    const pressed = this.burstPending;
    this.burstPending = false;
    return pressed;
  }

  public consumeDash(): boolean {
    const p = this.dashPending;
    this.dashPending = false;
    return p;
  }

  public consumeOverdrive(): boolean {
    const p = this.overdrivePending;
    this.overdrivePending = false;
    return p;
  }

  public consumePause(): boolean {
    const p = this.pausePending;
    this.pausePending = false;
    return p;
  }

  public consumeModalAction(): ModalGamepadAction {
    return this.modalActionQueue.shift() ?? null;
  }

  public clearKeys(): void {
    this.keys.clear();
    this.touch.reset();
    this.wingPending = false;
    this.burstPending = false;
    this.padFireHeld = false;
    this.dashPending = false;
    this.overdrivePending = false;
    this.pausePending = false;
    this.mouseDown = false;
    this.aimClickPending = false;
    this.modalActionQueue.length = 0;
  }

  public direction(): [number, number] {
    if (this.touch.vector) return this.touch.vector;
    let x = 0;
    let y = 0;
    if (this.keys.has('KeyA') || this.keys.has('ArrowLeft')) x -= 1;
    if (this.keys.has('KeyD') || this.keys.has('ArrowRight')) x += 1;
    if (this.keys.has('KeyW') || this.keys.has('ArrowUp')) y -= 1;
    if (this.keys.has('KeyS') || this.keys.has('ArrowDown')) y += 1;

    if (x === 0 && y === 0 && this.padConnected) {
      return this.padVec;
    }
    const len = Math.hypot(x, y);
    return len > 1 ? [x / len, y / len] : [x, y];
  }
}
