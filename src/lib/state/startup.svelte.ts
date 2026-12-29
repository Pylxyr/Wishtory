import { asError, backend } from '../backend/client';
import type { ApiError, GameId, UpgradeNotice } from '../backend/types.gen';
import { GAMES } from '../domain/games';
import { tidyNickname } from '../domain/nickname';
import { accounts } from './accounts.svelte';
import { catalog } from './catalog.svelte';
import { library } from './library.svelte';
import { accountKey, prefs } from './prefs.svelte';
import { session } from './session.svelte';
import { toasts } from './toasts.svelte';

const DAY = 86_400_000;
/** How long the first page may wait for its own figures. They come from the disk of this PC; longer, and its outline stands. */
const WITH_THE_PAGE_MS = 100;

/** What the Overview of a game is drawn with: its banners and the figures of its account. */
const ahead = (game: GameId): Promise<unknown> => {
  const account = session.accountIn(game);
  return Promise.all([catalog.ahead(game, session.timezoneIn(game)), account && library.ahead(account)]);
};

/** Opening the app: what must be there before a page is shown, then the quiet checks nobody waits for. */
class Startup {
  /** Pages are shown once this is `ready`, so `session.account` being null there means there is no account. */
  phase = $state<'loading' | 'ready' | 'failed'>('loading');
  error = $state.raw<ApiError | null>(null);
  /** What an upgrade of the saved history did, until the person has put it away. */
  upgrade = $state.raw<UpgradeNotice | null>(null);
  /** Which Wishtory this is; null until it is known. */
  version = $state<string | null>(null);

  async run(): Promise<void> {
    try {
      this.error = await backend.startupError();
      if (!this.error) {
        // The notice stays saved until it is put away, so one that cannot be read now is there at the next start.
        const about = backend.getAbout().then((a) => a.version).catch(() => null);
        [, , this.upgrade, this.version] = await Promise.all([accounts.load(), catalog.load(), backend.getUpgradeNotice().catch(() => null), about]);
        forgetOldUpdate(this.version);
        // So that the first page is not drawn twice, once without its figures and once with them.
        await Promise.race([ahead(session.game), new Promise((done) => setTimeout(done, WITH_THE_PAGE_MS))]);
      }
    } catch (e) {
      this.error = asError(e);
    }
    this.phase = this.error ? 'failed' : 'ready';
    if (this.error) return;
    // The other games too: a change of game then shows all of it at once.
    for (const game of GAMES) void ahead(game);
    // Before the daily backup, so that backup already carries the nicknames.
    await moveNicknames().catch(() => {});
    await Promise.allSettled([backend.cloudBackupIfDue(), checkCatalog(), checkApp()]);
  }

  /** Puts the notice about the upgrade away for good. */
  async dismissUpgrade(): Promise<void> {
    await backend.dismissUpgradeNotice();
    this.upgrade = null;
  }
}
export const startup = new Startup();

/**
 * Nicknames used to live in this window's storage. Moves them into the database, once. An entry is only removed when it
 * is safely stored, or when the database already has a nickname for that account (which wins). One for an account that
 * is not saved right now stays, and moves when the account appears.
 */
async function moveNicknames(): Promise<void> {
  let moved = false;
  for (const [key, old] of Object.entries(prefs.aliases)) {
    const account = accounts.list.find((a) => accountKey(a) === key);
    if (!account) continue;
    const name = tidyNickname(String(old));
    if (name && !account.nickname) {
      try {
        await backend.setAccountNickname(account.game, account.uid, name);
        moved = true;
      } catch (e) {
        toasts.error({ code: 'other', message: `A saved nickname could not be moved into the database: ${asError(e).message}` });
        continue;
      }
    }
    delete prefs.aliases[key];
  }
  if (moved) await accounts.load();
}

/** The core asks the network at most once a day, so this is cheap. Nothing here may fail loudly: the person did not ask. */
async function checkCatalog(): Promise<void> {
  const { status } = await backend.checkCatalog(false);
  if (status === 'applied') await catalog.reload();
  if (status !== 'needs_review') return;
  await catalog.reloadStatus();
  const waiting = catalog.status?.waiting;
  if (!waiting || waiting.dismissed || prefs.reviewNoticeFor === waiting.version) return;
  prefs.reviewNoticeFor = waiting.version;
  toasts.info('A game catalog update is waiting for your review in Settings.');
}

/**
 * After Wishtory itself was updated, what is known about newer versions is about the one before. It goes before the first
 * page is shown, so that nobody is told to install what they just did, also where the new answer cannot be had.
 */
function forgetOldUpdate(version: string | null): void {
  if (!version || !prefs.appUpdate || prefs.appUpdate.current === version) return;
  prefs.appUpdate = null;
  prefs.appUpdateCheckedAt = 0;
}

/** Once a day. A time in the future is from a clock that was wrong, and would keep this quiet until then. */
async function checkApp(): Promise<void> {
  const since = Date.now() - prefs.appUpdateCheckedAt;
  if (since >= 0 && since < DAY) return;
  prefs.appUpdate = await backend.checkAppUpdate();
  prefs.appUpdateCheckedAt = Date.now();
}
