import { SvelteMap } from 'svelte/reactivity';

/** How long an address that failed is left alone. */
const PAUSE_MS = 10 * 60_000;

/**
 * Remembers which picture addresses work, for every picture on every page. One that failed is not asked for again and
 * again: its place shows the next address, or the item's initial, until some time has passed or the PC is back online.
 */
class Pictures {
  #failed = new SvelteMap<string, number>();
  #loaded = new Set<string>();

  constructor() {
    if (typeof addEventListener === 'function') addEventListener('online', () => this.#failed.clear());
  }

  /** The best address that has not failed lately; null when none is left. */
  best(urls: readonly string[]): string | null {
    return urls.find((url) => {
      const failedAt = this.#failed.get(url);
      return failedAt === undefined || Date.now() - failedAt > PAUSE_MS;
    }) ?? null;
  }
  /** Whether it was shown before, so it can appear at once instead of fading in. */
  seen(url: string): boolean { return this.#loaded.has(url); }

  loaded(url: string): void { this.#loaded.add(url); }
  failed(url: string): void { this.#failed.set(url, Date.now()); }
}
export const pictures = new Pictures();
