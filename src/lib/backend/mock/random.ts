/** Repeatable random numbers: the same seed always gives the same sequence (mulberry32). */
export class Random {
  #state: number;
  constructor(seed: number) { this.#state = seed >>> 0; }

  /** From 0 up to, but not including, 1. */
  next(): number {
    this.#state = (this.#state + 0x6d2b79f5) >>> 0;
    let t = this.#state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  }
  chance(share: number): boolean { return this.next() < share; }
  /** A whole number from `from` to `to`, both included. */
  between(from: number, to: number): number { return from + Math.floor(this.next() * (to - from + 1)); }
  pick<T>(list: readonly T[]): T { return list[Math.floor(this.next() * list.length)]; }
}
