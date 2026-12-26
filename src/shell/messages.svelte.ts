import { untrack } from 'svelte';
import { SvelteSet } from 'svelte/reactivity';
import { backend } from '../lib/backend/client';
import type { ApiError } from '../lib/backend/types.gen';
import { plural } from '../lib/domain/format';
import { isGamePage } from '../lib/domain/pages';
import { refreshFailure, refreshWarning } from '../lib/domain/refresh-help';
import { catalog, isUnexpected, library, refresh, session, startup, toasts } from '../lib/state';
import type { IconName } from '../lib/ui';

/** One message that stands above the page until it is settled or put away. */
export interface Strip {
  /** Another id is another message, which a screen reader reads out. */
  id: 'figures' | 'failed' | 'catalog' | 'refreshed' | 'upgrade';
  kind: 'info' | 'error';
  /** What has happened. Both this and `text` fit on one line each when the words are our own. */
  title: string;
  /** What it means, or what to do about it. */
  text?: string;
  /** The one thing to do about it. */
  action?: { label: string; icon?: IconName; busy?: boolean; run: () => unknown };
  /** Set when there is more to it than the message says, so that its details can be copied for a report. */
  problem?: ApiError;
  /** Puts it away; missing where it has to be settled. */
  close?: () => unknown;
}

const removed = (doubles: number, file: string) => `${plural(doubles, 'doubled pull')} from a ${file} ${doubles === 1 ? 'was' : 'were'} removed`;
const CHANGED = 'Totals and pity may have changed.';

/** An action that says only when it does not work, and until it does. */
const failing = (about: string, what: () => Promise<void>) => () => what().then(() => toasts.settled(about), (e) => toasts.error(e, { about }));

/** News that nobody asked for. It never pushes a page that is already there: it comes with a page. */
const UNASKED: readonly Strip['id'][] = ['catalog', 'upgrade'];
/** How long after a page came its news still counts as part of it. */
const WITH_THE_PAGE_MS = 100;

/** The messages of the whole app, the most urgent first. A page shows only its own, which belong to something on it. */
class Messages {
  /** Which of them are being tried again. */
  #trying = new SvelteSet<Strip['id']>();
  /** The news that stands already. */
  #placed = new SvelteSet<Strip['id']>();

  /** A refresh that runs is not among them: it says so in the place of its button, and nothing is pushed down for it. */
  list = $derived([this.#figures(), this.#failed(), this.#catalog(), this.#refreshed(), this.#upgrade()].filter((s) => s !== null));

  /** The news that waits for the next page. A dot in the rail says that there is some. */
  held = $derived(this.list.filter((s) => UNASKED.includes(s.id) && !this.#placed.has(s.id)));
  /** What stands above the page. */
  shown = $derived(this.list.filter((s) => !this.held.includes(s)));

  /** Places the news with each page that comes: the first one, and every change of page or game. Called by what shows it. */
  arrive(): void {
    let coming = $state(false);
    $effect(() => {
      void session.visit;
      if (startup.phase !== 'ready') return;
      coming = true;
      const there = setTimeout(() => (coming = false), WITH_THE_PAGE_MS);
      return () => clearTimeout(there);
    });
    $effect(() => {
      const news = this.list.map((s) => s.id), now = coming;
      untrack(() => {
        for (const id of this.#placed) if (!news.includes(id)) this.#placed.delete(id); // gone, and news again if it comes back
        if (now) for (const id of news) this.#placed.add(id);
      });
    });
  }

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
      action: { label: 'Show the safety copy', run: failing('safety-folder', backend.openSafetyFolder) }, close: failing('dismiss-upgrade', () => startup.dismissUpgrade())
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
