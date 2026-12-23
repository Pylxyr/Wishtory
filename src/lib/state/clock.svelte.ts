const MINUTE = 60_000;
/** A timer may fire a touch early, which would show the old minute for another whole one. */
const MARGIN = 20;

/** The time everything on screen is counted from. It moves on every full minute and whenever a banner opens or closes. */
class Clock {
  #now = $state(Date.now());

  /** Milliseconds since 1970. Reading it in a template or `$derived` keeps that up to date by itself. */
  get now(): number { return this.#now; }

  /** Keeps the clock going until the returned function is called. `edges` are the moments it must not miss. */
  run(edges: readonly number[]): () => void {
    let timer: ReturnType<typeof setTimeout>;
    const tick = () => {
      clearTimeout(timer);
      const now = Date.now();
      this.#now = now;
      const minute = (Math.floor(now / MINUTE) + 1) * MINUTE;
      const edge = edges.find((e) => e > now) ?? Infinity;
      timer = setTimeout(tick, Math.min(minute, edge) - now + MARGIN);
    };
    // A sleeping PC stops the timer, so the time is also read when the window comes back.
    const wake = () => { if (!document.hidden) tick(); };
    tick();
    if (typeof document !== 'undefined') document.addEventListener('visibilitychange', wake);
    return () => {
      clearTimeout(timer);
      if (typeof document !== 'undefined') document.removeEventListener('visibilitychange', wake);
    };
  }
}
export const clock = new Clock();
