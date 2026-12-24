import type { SceneNews } from './types';

/** The browser normally gives a lost context back within a moment. After this long it will not. */
const PATIENCE = 4000;
/** A scene that ran this long was fine; what breaks it later is a new matter, such as sleep or a new driver. */
const PROVEN = 60_000;
const TRIES = 3;

export interface Stage {
  /** The scene's canvas shows (true) or must be hidden at once (false). */
  live(on: boolean): void;
  /** Ends the scene. */
  close(): void;
  /** Starts a new one on a new canvas: one that was handed to a worker or lost for good cannot be used again. */
  open(): void;
}

/** Decides when the still picture stands in, and when another start is worth trying. */
export class Keeper {
  private tries = 0;
  private gaveUp = false;
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(private stage: Stage) {}

  hear(kind: SceneNews['kind']) {
    if (kind === 'level') return;
    clearTimeout(this.timer);
    this.stage.live(kind === 'drawn');
    if (kind === 'drawn') this.timer = setTimeout(() => (this.tries = 0), PROVEN);
    else if (kind === 'lost') this.timer = setTimeout(() => this.again(), PATIENCE);
    else this.again();
  }

  /** Another game needs other programs; it may well work where the last one did not. */
  retry() {
    if (!this.gaveUp) return;
    this.gaveUp = false;
    this.tries = 0;
    this.stage.open();
  }

  stop() {
    clearTimeout(this.timer);
  }

  private again() {
    this.stage.close();
    this.gaveUp = this.tries >= TRIES;
    if (this.gaveUp) return;
    this.tries++;
    this.stage.open();
  }
}
