import { SvelteSet } from 'svelte/reactivity';
import { backend } from '../lib/backend/client';
import type { ApiError } from '../lib/backend/types.gen';
import { plural } from '../lib/domain/format';
import { INFO } from '../lib/domain/games';
import { isGamePage } from '../lib/domain/pages';
import { refreshFailure, refreshWarning } from '../lib/domain/refresh-help';
import { catalog, isUnexpected, library, refresh, session, startup, toasts } from '../lib/state';
import type { IconName } from '../lib/ui';

/** One message that stands above the page until it is settled or put away. */
export interface Strip {
  /** Another id is another message, which a screen reader reads out. */
  id: 'figures' | 'failed' | 'running' | 'catalog' | 'refreshed' | 'upgrade';
  kind: 'info' | 'error';
  /** What has happened. Both this and `text` fit on one line each when the words are our own. */
  title: string;
  /** What it means, or what to do about it. */
  text?: string;
  /** In place of `text`, what keeps changing: shown, and not read out every time. */
  count?: string;
  /** The one thing to do about it. */
  action?: { label: string; icon?: IconName; busy?: boolean; run: () => unknown };
  /** Set when there is more to it than the message says, so that its details can be copied for a report. */
  problem?: ApiError;
  /** Puts it away; missing where it has to be settled. */
  close?: () => unknown;
}

const removed = (doubles: number, file: string) => `${plural(doubles, 'doubled pull')} from a ${file} ${doubles === 1 ? 'was' : 'were'} removed`;
const CHANGED = 'Totals and pity may have changed.';

const failing = (what: () => Promise<void>) => () => what().catch((e) => toasts.error(e));

/** The messages of the whole app, the most urgent first. A page shows only its own, which belong to something on it. */
class Messages {
  /** Which of them are being tried again. */
  #trying = new SvelteSet<Strip['id']>();

  /** What runs comes first: it can be stopped, and nobody should have to look for that. */
  list = $derived([this.#running(), this.#figures(), this.#failed(), this.#catalog(), this.#refreshed(), this.#upgrade()].filter((s) => s !== null));

  /** What the page shows is not there, or is not true any more. Only the pages of a game show it. */
  #figures(): Strip | null {
    const { error, outdated } = library;
    if (!error || !isGamePage(session.page)) return null;
    return {
      id: 'figures', kind: 'error', title: outdated ? 'What you see is from before the last change' : 'This account’s pulls could not be loaded', text: error.message,
      action: this.#tryAgain('figures', () => library.reload()), problem: error
    };
  }
  #failed(): Strip | null {
    const now = refresh.state;
    if (now.phase !== 'failed') return null;
    return {
      id: 'failed', kind: 'error', ...refreshFailure(now.error, now.game), action: { label: 'Use a history link', icon: 'link', run: () => refresh.openLink(now.game) },
      problem: isUnexpected(now.error) || now.error.code === 'network' ? now.error : undefined, close: () => refresh.dismiss()
    };
  }
  #running(): Strip | null {
    const now = refresh.state;
    if (now.phase !== 'running') return null;
    const { message, progress, cancelling } = now;
    return {
      id: 'running', kind: 'info', title: now.game === session.game ? message : `${INFO[now.game].short}: ${message}`,
      count: progress ? `Pool ${progress.pool_index + 1} of ${progress.pool_count}, ${plural(progress.pulls, 'pull')} read` : undefined,
      action: { label: 'Stop refresh', busy: cancelling, run: () => refresh.cancel() }
    };
  }
  #catalog(): Strip | null {
    const { trouble } = catalog;
    if (!trouble || (trouble.what === 'banners' && !isGamePage(session.page))) return null;
    return {
      id: 'catalog', kind: 'error', title: trouble.what === 'banners' ? 'The banners could not be loaded' : 'New names and pictures could not be loaded', text: `Your pulls are safe. ${trouble.error.message}`,
      action: this.#tryAgain('catalog', () => catalog.reload()), problem: trouble.error
    };
  }
  /** How many pulls are new is said in passing. This is what changes figures the person knows, or is missing. */
  #refreshed(): Strip | null {
    const now = refresh.state;
    if (now.phase !== 'done') return null;
    const { repeats_removed: doubles, warning } = now.summary;
    if (!doubles && !warning) return null;
    const gone = removed(doubles, 'file'), close = () => refresh.dismiss();
    if (!warning) return { id: 'refreshed', kind: 'info', title: gone, text: CHANGED, close };
    const { title, text } = refreshWarning(warning, now.game); // what is missing matters more than what was tidied up
    return { id: 'refreshed', kind: 'info', title, text: [text, doubles && `${gone}. ${CHANGED}`].filter(Boolean).join(' ') || undefined, close };
  }
  /** There is no way back to offer: bringing the safety copy back would settle the same pulls again. */
  #upgrade(): Strip | null {
    const done = startup.upgrade;
    return done && {
      id: 'upgrade', kind: 'info', title: removed(done.pulls_saved_twice, 'Paimon.moe file'), text: `${CHANGED} A safety copy is kept.`,
      action: { label: 'Show the safety copy', run: failing(backend.openSafetyFolder) }, close: failing(() => startup.dismissUpgrade())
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
