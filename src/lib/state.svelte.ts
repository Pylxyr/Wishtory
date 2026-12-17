import { api, asError } from './api';
import { INFO, gameFromKey } from './gameinfo';
import { applyPalette } from './themes';
import { loadPrefs, savePrefs, type Prefs } from './prefs';
import type * as T from './types';
import type { GameId } from './types';

export type Page = 'overview' | 'history' | 'import' | 'accounts' | 'settings' | 'about';
export interface Toast { id: number; text: string; kind: 'ok' | 'err' | 'info' }
export interface RefreshState { game: GameId; phase: 'running' | 'done' | 'failed'; message: string; summary?: T.FetchSummary; error?: T.ApiError }

class App {
  game = $state<GameId>('genshin');
  page = $state<Page>('overview');
  prefs = $state<Prefs>(loadPrefs());
  ready = $state(false);
  startupError = $state<T.ApiError | null>(null);

  accounts = $state<T.Account[]>([]);
  uids = $state<Partial<Record<GameId, string>>>({});
  meta = $state<T.GameMeta[]>([]);
  catalog = $state<T.GameCatalog | null>(null);
  banners = $state<T.BannerList | null>(null);
  pity = $state<T.BannerPity[]>([]);
  pityLoading = $state(false);
  selectedBanner = $state<string | null>(null);
  catalogStatus = $state<T.CatalogStatus | null>(null);

  refresh = $state<RefreshState | null>(null);
  toasts = $state<Toast[]>([]);
  prefersDark = $state(true);
  /** Bumped on every page or game change; keys the page transition so each game can animate it its own way. */
  navTick = $state(0);
  private seq = 0;
  private pityToken = 0;
  /** The last pity of each account, shown at once when its game is opened again while the new one loads. */
  private pityCache = new Map<string, T.BannerPity[]>();

  info = $derived(INFO[this.game]);
  dark = $derived(this.prefs.mode === 'system' ? this.prefersDark : this.prefs.mode === 'dark');
  gameAccounts = $derived(this.accounts.filter((a) => a.game === this.game));
  account = $derived(this.gameAccounts.find((a) => a.uid === this.uids[this.game]) ?? this.gameAccounts[0] ?? null);
  index = $derived.by(() => {
    const byName = new Map<string, T.CatalogItem>();
    const byId = new Map<string, T.CatalogItem>();
    for (const i of this.catalog?.items ?? []) {
      byId.set(`${i.game}|${i.id}`, i);
      const k = `${i.game}|${i.name.toLowerCase()}`;
      if (!byName.has(k)) byName.set(k, i);
      for (const a of i.aliases) if (!byName.has(`${i.game}|${a.toLowerCase()}`)) byName.set(`${i.game}|${a.toLowerCase()}`, i);
    }
    return { byName, byId };
  });

  constructor() {
    if (typeof window !== 'undefined') {
      const q = window.matchMedia('(prefers-color-scheme: dark)');
      this.prefersDark = q.matches;
      q.addEventListener('change', (e) => (this.prefersDark = e.matches));
      const g = localStorage.getItem('wishtory.game');
      const found = g ? (Object.values(INFO).find((i) => i.id === g)?.id ?? gameFromKey(g)) : null;
      if (found) this.game = found;
      const p = localStorage.getItem('wishtory.page') as Page | null;
      if (p && ['overview', 'history', 'import', 'accounts', 'settings', 'about'].includes(p)) this.page = p;
    }
  }

  /** Writes theme variables and the data-* hooks the stylesheet's per-game skins and animations key on. */
  paint() {
    applyPalette(this.prefs.themeId, this.dark, this.game);
    const r = document.documentElement;
    r.dataset.game = this.game;
    r.dataset.motion = this.prefs.motion ? 'on' : 'off';
    r.dataset.density = this.prefs.comfortable ? 'comfortable' : 'compact';
  }

  setPrefs(patch: Partial<Prefs>) {
    this.prefs = { ...this.prefs, ...patch };
    savePrefs(this.prefs);
  }

  toast(text: string, kind: Toast['kind'] = 'info') {
    const id = ++this.seq;
    this.toasts = [...this.toasts, { id, text, kind }];
    setTimeout(() => (this.toasts = this.toasts.filter((t) => t.id !== id)), kind === 'err' ? 7000 : 4000);
  }

  /** Opens a page. Choosing the page that is already open does nothing, so it is not rebuilt and fetched again. */
  go(page: Page) {
    if (page === this.page) return;
    this.page = page;
    this.navTick++;
    localStorage.setItem('wishtory.page', page);
  }
  openGame(game: GameId) {
    const page = this.page === 'overview' || this.page === 'history' ? this.page : 'overview';
    if (game === this.game && page === this.page) return;
    this.game = game;
    this.page = page;
    this.navTick++; // the game or the page changed, so the view is built again
    localStorage.setItem('wishtory.game', game);
    localStorage.setItem('wishtory.page', page);
    this.selectedBanner = null;
    this.showCachedPity();
    void this.loadPity();
  }
  pickAccount(uid: string) {
    this.uids = { ...this.uids, [this.game]: uid };
    this.selectedBanner = null;
    this.showCachedPity();
    void this.loadPity();
  }
  private static pityKey = (a: T.Account) => `${a.game}|${a.uid}`;
  /** Never shows another account's pity: the cached figures of this one, or nothing (a skeleton) until they load. */
  private showCachedPity() {
    const acc = this.account;
    this.pity = (acc && this.pityCache.get(App.pityKey(acc))) || [];
  }

  async start() {
    try {
      this.startupError = await api.startupError();
      if (this.startupError) return;
      const [meta, accounts, catalog, banners, status] = await Promise.all([
        api.gameMeta(), api.listAccounts(), api.getCatalog(), api.getBanners(), api.getCatalogStatus()
      ]);
      this.meta = meta; this.accounts = accounts; this.catalog = catalog; this.banners = banners; this.catalogStatus = status;
      this.appUpdate = this.prefs.appUpdate;
      await this.loadPity();
    } catch (e) {
      this.startupError = asError(e);
    } finally {
      this.ready = true;
    }
    if (!this.startupError) {
      // Before the daily backup, so that backup already carries the nicknames. Never blocks or breaks starting.
      await this.migrateNicknames().catch(() => {});
      // Once a day, if cloud backup is on. The core decides whether one is due; nothing happens when it is off.
      void api.cloudBackupIfDue().catch(() => {});
      void this.checkForUpdates();
    }
  }

  /** What a newer Wishtory the last daily check found; drives the dot on About. */
  appUpdate = $state<T.AppUpdate | null>(null);
  private noticeShown = false;

  /**
   * Quiet checks at start: the game catalog (the core keeps its own once-a-day gate, so this is cheap) and the app
   * itself (once a day, remembered). Nothing here may fail loudly: the person did not ask.
   */
  private async checkForUpdates() {
    try {
      const r = await api.checkCatalog(false);
      if (r.status === 'applied') await this.reloadCatalog();
      else if (r.status === 'needs_review') {
        this.catalogStatus = await api.getCatalogStatus();
        const waiting = this.catalogStatus.waiting;
        if (waiting && !waiting.dismissed && !this.noticeShown && this.prefs.reviewNoticeFor !== waiting.version) {
          this.noticeShown = true;
          this.setPrefs({ reviewNoticeFor: waiting.version });
          this.toast('A game catalog update is waiting for your review in Settings.');
        }
      }
    } catch { /* offline or not published yet: the next start asks again */ }
    if (Date.now() - this.prefs.appUpdateCheckedAt < 86_400_000) return;
    try {
      const update = await api.checkAppUpdate();
      this.appUpdate = update;
      this.setPrefs({ appUpdateCheckedAt: Date.now(), appUpdate: update });
    } catch { /* same */ }
  }

  /** Reloads everything a new catalog release changes (items, banners, status) and then the pity built on it. */
  async reloadCatalog() {
    const [catalog, banners, status] = await Promise.all([api.getCatalog(), api.getBanners(), api.getCatalogStatus()]);
    this.catalog = catalog; this.banners = banners; this.catalogStatus = status;
    this.pityCache.clear();
    await this.loadPity();
  }

  /** Reloads the account list and the pity that depends on it. Everything a refresh, import, delete or restore changes goes through here. */
  async reloadAccounts() {
    this.accounts = await api.listAccounts();
    this.pityCache.clear();
    await this.loadPity();
  }

  async loadPity() {
    const acc = this.account;
    const token = ++this.pityToken;
    if (!acc) {
      this.pity = [];
      this.pityLoading = false;
      return;
    }
    this.pityLoading = true;
    try {
      const pity = await api.getPity(acc.game, acc.uid);
      if (token === this.pityToken) {
        this.pity = pity;
        this.pityCache.set(App.pityKey(acc), pity);
      }
    } catch (e) {
      this.toast(asError(e).message, 'err');
    } finally {
      if (token === this.pityToken) this.pityLoading = false;
    }
  }

  get refreshing() { return this.refresh?.phase === 'running'; }

  async refreshGame(full = false, url?: string) {
    if (this.refreshing) return; // a second click must not start a second fetch
    const game = this.game;
    this.refresh = { game, phase: 'running', message: 'Looking for the history page you opened in the game…' };
    const onEvent = (e: T.RefreshEvent) => {
      if (e.kind === 'progress') this.refresh = { game, phase: 'running', message: e.message };
      else if (e.kind === 'finished') {
        this.refresh = { game, phase: 'done', message: '', summary: e.summary ?? undefined };
        if (e.summary) this.setPrefs({ lastRefresh: { ...this.prefs.lastRefresh, [`${e.summary.game}|${e.summary.uid}`]: Date.now() } });
        void this.reloadAccounts();
      } else this.refresh = { game, phase: 'failed', message: e.message, error: e.error ?? undefined };
    };
    try {
      if (url) await api.fetchHistory(game, url, full, onEvent);
      else await api.refreshFromGame(game, full, onEvent);
    } catch (e) {
      this.refresh = { game, phase: 'failed', message: asError(e).message, error: asError(e) };
    }
  }

  /** How an account is shown: its nickname and UID, or the UID alone. */
  label(a: T.Account) { return a.nickname ? `${a.nickname} · ${a.uid}` : a.uid; }

  /** Saves a nickname (blank clears it) in the database, then shows what is really stored: trimmed, or the old name after a refusal. */
  async setNickname(a: T.Account, nickname: string) {
    try {
      await api.setAccountNickname(a.game, a.uid, nickname);
      this.toast(nickname.trim() ? 'Nickname saved.' : 'Nickname cleared.', 'ok');
    } catch (e) {
      this.toast(asError(e).message, 'err');
    }
    await this.reloadAccounts();
  }

  /**
   * Nicknames used to live in this window's local storage. Moves them into the database, once. An entry is only
   * removed when it is safely stored, or when the database already has a nickname for that account (which wins).
   * One for an account that is not saved right now stays, and moves when the account appears.
   */
  private async migrateNicknames() {
    const legacy = Object.entries(this.prefs.aliases);
    if (!legacy.length) return;
    const keep: Record<string, string> = {};
    let failure: string | null = null;
    let moved = false;
    for (const [key, value] of legacy) {
      const account = this.accounts.find((a) => `${a.game}|${a.uid}` === key);
      if (!account) { keep[key] = value; continue; }
      // The old field accepted anything, so tidy it the way the core demands before sending it.
      const name = [...value.replace(/[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/gu, '').trim()].slice(0, 40).join('').trim();
      if (!name || account.nickname) continue;
      try {
        await api.setAccountNickname(account.game, account.uid, name);
        moved = true;
      } catch (e) {
        keep[key] = value;
        failure = asError(e).message;
      }
    }
    this.setPrefs({ aliases: keep });
    if (moved) await this.reloadAccounts(); // nothing changed in the database otherwise
    if (failure) this.toast(`A saved nickname could not be moved into the database: ${failure}`, 'err');
  }
  itemByName(name: string) { return this.index.byName.get(`${INFO[this.game].key}|${name.toLowerCase()}`); }
}

export const app = new App();
