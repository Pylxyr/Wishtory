import { SvelteSet } from 'svelte/reactivity';
import { backend } from '../lib/backend/client';
import type { ApiError } from '../lib/backend/types.gen';
import { plural } from '../lib/domain/format';
import { INFO } from '../lib/domain/games';
import { refreshHelp } from '../lib/domain/refresh-help';
import { catalog, isUnexpected, library, refresh, session, startup, toasts } from '../lib/state';
import type { IconName } from '../lib/ui';

/** One message that stands above the page until it is settled or put away. */
export interface Strip {
  /** Another id is another message, which a screen reader reads out. */
  id: 'figures' | 'failed' | 'running' | 'catalog' | 'refreshed' | 'upgrade';
  kind: 'info' | 'error';
  title?: string;
  text: string;
  /** What keeps changing: shown, and not read out every time. */
  count?: string;
  /** The one thing to do about it. */
  action?: { label: string; icon?: IconName; busy?: boolean; run: () => unknown };
  /** Set when the message cannot say what to do about it, so that its details can be copied for a report. */
  problem?: ApiError;
  /** Puts it away; missing where it has to be settled. */
  close?: () => unknown;
}

const failing = (what: () => Promise<void>) => () => what().catch((e) => toasts.error(e));

/** The messages of the whole app, the most urgent first. A page shows only its own, which belong to something on it. */
class Messages {
  /** Which of them are being tried again. */
  #trying = new SvelteSet<Strip['id']>();

  list = $derived([this.#figures(), this.#failed(), this.#running(), this.#catalog(), this.#refreshed(), this.#upgrade()].filter((s) => s !== null));

  /** What the page shows is not there, or is not true any more. */
  #figures(): Strip | null {
    const { error, outdated } = library;
    if (!error) return null;
    return {
      id: 'figures', kind: 'error', title: outdated ? 'What you see is from before the last change' : 'This account’s history could not be loaded',
      text: outdated ? `The new figures could not be loaded. ${error.message}` : error.message,
      action: this.#tryAgain('figures', () => library.reload()), problem: error
    };
  }
  #failed(): Strip | null {
    const now = refresh.state;
    if (now.phase !== 'failed') return null;
    return {
      id: 'failed', kind: 'error', title: `${INFO[now.game].short} could not be refreshed`, text: [now.error.message, refreshHelp(now.error.code, now.game)].filter(Boolean).join(' '),
      action: { label: 'Use a history link', icon: 'link', run: () => refresh.openLink(now.game) }, problem: isUnexpected(now.error) ? now.error : undefined, close: () => refresh.dismiss()
    };
  }
  #running(): Strip | null {
    const now = refresh.state;
    if (now.phase !== 'running') return null;
    const { message, progress, cancelling } = now;
    return {
      id: 'running', kind: 'info', text: now.game === session.game ? message : `${INFO[now.game].short}: ${message}`,
      count: progress ? `Pool ${progress.pool_index + 1} of ${progress.pool_count}, ${plural(progress.pulls, 'pull')} read` : undefined,
      action: { label: 'Stop refresh', busy: cancelling, run: () => refresh.cancel() }
    };
  }
  #catalog(): Strip | null {
    const { error } = catalog;
    return error && {
      id: 'catalog', kind: 'error', title: 'The game catalog could not be loaded', text: `Banners may be missing. Your saved history is not affected. ${error.message}`,
      action: this.#tryAgain('catalog', () => catalog.reload()), problem: error
    };
  }
  /** How many pulls are new is said in passing. This is what changes figures the person knows, or is missing. */
  #refreshed(): Strip | null {
    const now = refresh.state;
    if (now.phase !== 'done') return null;
    const { repeats_removed: doubles, warning } = now.summary;
    if (!doubles && !warning) return null;
    return {
      id: 'refreshed', kind: 'info', title: doubles ? `${plural(doubles, 'pull')} from a file had been saved twice` : undefined,
      text: [doubles && 'The doubles are gone, so totals and pity may have changed.', warning].filter(Boolean).join(' '), close: () => refresh.dismiss()
    };
  }
  /** There is no way back to offer: bringing the copy back would settle the same pulls again. */
  #upgrade(): Strip | null {
    const done = startup.upgrade;
    return done && {
      id: 'upgrade', kind: 'info', title: `${plural(done.pulls_saved_twice, 'pull')} had been saved twice`,
      text: 'They came from a Paimon.moe file and from the game. The doubles are gone, so totals and pity may have changed. Your history from before is kept as a file.',
      action: { label: 'Show the file', run: failing(backend.openSafetyFolder) }, close: failing(() => startup.dismissUpgrade())
    };
  }

  #tryAgain(id: Strip['id'], again: () => Promise<unknown>): Strip['action'] {
    const run = async () => {
      this.#trying.add(id);
      try { await again(); } finally { this.#trying.delete(id); }
    };
    return { label: 'Try again', busy: this.#trying.has(id), run };
  }
}
export const messages = new Messages();
