import { tick } from 'svelte';
import { SvelteMap } from 'svelte/reactivity';
import { backend } from '../backend/client';
import type { Gap, Missing } from '../backend/types.gen';
import { library } from './library.svelte';
import { accountKey } from './prefs.svelte';
import { session } from './session.svelte';
import { toasts } from './toasts.svelte';

// One answer covers all pools. Leaving a page or scrolling a row away must not let a second answer race the first.
const pending = new SvelteMap<string, { answer: Missing | null }>();

export function gapAnswers() {
  const account = session.account;
  const key = account && accountKey(account);
  const current = () => session.account && accountKey(session.account) === key;
  return {
    get saying() { return key ? pending.get(key) : undefined; },
    async say(gap: Gap, answer: Missing | null, place: HTMLElement | undefined) {
      if (!account || !key || !current() || pending.has(key)) return;
      const visit = session.visit;
      const hadFocus = place?.contains(document.activeElement);
      pending.set(key, { answer });
      try {
        await backend.answerGap(account.game, account.uid, gap, answer);
        if (current()) toasts.settled('gap');
      } catch (e) {
        if (current()) toasts.error(e, { about: 'gap' });
      } finally {
        // Even a refused answer can mean something else was saved. Re-read the question as well as both counters.
        await library.reload();
        pending.delete(key);
      }
      await tick();
      if (hadFocus && session.visit === visit && place?.isConnected && document.activeElement === document.body) {
        place.querySelector('button')?.focus();
      }
    }
  };
}
