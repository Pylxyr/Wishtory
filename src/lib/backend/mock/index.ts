// A stand-in for the Rust side, used only when the window is opened in a plain browser (or a test) with VITE_MOCK=1. It
// answers the whole contract from this repository's real catalog and a made-up, repeatable pull history.
// `options.ts` lists what can be chosen in the address.
import type * as T from '../types.gen';
import type { Args, Command, Commands, ImportChannel, Invoke, Result } from '../commands';
import { mostCopies } from './analysis';
import { bannersFor, catalog, pools } from './game-data';
import { readOptions } from './options';
import { World } from './world';

type Handlers = { [C in Command]: (args: Commands[C]['args']) => Commands[C]['result'] | Promise<Commands[C]['result']> };

/** Tests can replace the answer of a command here, before the page loads or while it runs, and see what was called. */
export interface TestHooks {
  __wishtoryMock?: { [C in Command]?: (args: Args<C>, real: () => Promise<Result<C>>) => Result<C> | Promise<Result<C>> };
  __wishtoryCalls?: { cmd: Command; args: unknown }[];
}

const options = readOptions(globalThis.location?.search ?? '');
const world = new World(options);
const hooks = globalThis as TestHooks;

const wait = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));
/** With `?slow=1` the first game, and the first account in it, answer last, so a page that mixes up late answers is caught. */
const SLOW: Record<T.GameId, number> = { genshin: 900, star_rail: 500, zenless: 200 };
const delay = (args: unknown) => {
  if (!options.slow) return 10;
  const { game, uid } = (args ?? {}) as { game?: T.GameId; uid?: string };
  if (!game) return 300;
  const first = !uid || world.accounts.find((a) => a.summary.game === game)?.summary.uid === uid;
  return first ? SLOW[game] : SLOW[game] / 2;
};
const DATA = 'C:\\Users\\Lumine\\AppData\\Roaming\\app.wishtory.desktop';
const DAMAGED = `Your saved history cannot be read because its file is damaged: ${DATA}\\wishtory.sqlite. Nothing was changed. To go back to the newest safety copy, move that file somewhere else, copy "2026-12-23-1830.db" from ${DATA}\\safety to its place and give it the name "wishtory.sqlite".`;
const refuse = (message: string, code: T.ErrorCode = 'other'): never => { throw { code, message } satisfies T.ApiError; };

/** The account a command is about. */
const accountOf = ({ game, uid }: { game: T.GameId; uid: string }) => world.account(game, uid) ?? refuse('That account is no longer saved in Wishtory.');

// ---- What the Rust side remembers between calls ----

// As in a real install, the version people see is lower than the item catalog's own, because each feed counts its own
// releases. A mock where they agree would hide a screen that shows the wrong one.
let status: T.CatalogStatus = {
  version: 5, components: { catalog: 6, banners: 5, rules: 1 }, generated_at: '2026-11-14T03:33:41Z', last_check: Math.floor(world.now / 1000) - 3600,
  auto_apply: true, waiting: { version: 6, generated_at: '2026-11-24T03:00:00Z', major: 0, minor: 1, info: 1, dismissed: false, affected_pulls: 1, affected_accounts: 1 }
};
const changes: T.ChangeEntry[] = [
  { id: 'items:hk4e:rename', scope: 'items', game: 'genshin', ids: ['10000149'], summary: 'Item renamed: "Anastasia" is now "Anastasya"', severity: 'minor', note: null },
  { id: 'banners:nap:3.4', scope: 'banners', game: 'zenless', ids: [], summary: 'Added banners for Version 3.4', severity: 'info', note: null }
];
let applied: T.CatalogHistoryEntry[] = [
  { version: 5, applied_at: Math.floor(world.now / 1000) - 12 * 86_400, automatic: true, affected_pulls: 0, changes_total: 1, changes: [{ ...changes[1], id: 'banners:nap:3.3', summary: 'Added banners for Version 3.3' }] }
];
let locations: T.GameLocations = {
  supported: true, locations: ['/home/you/Games/genshin'],
  detected: [{ path: '/home/you/.local/share/lutris/prefixes/genshin', games: ['genshin'] }, { path: '/home/you/.steam/steamapps/compatdata/1', games: ['star_rail', 'zenless'] }]
};
let cloud: T.CloudStatus = {
  available: true, state: options.cloud, account: options.cloud === 'signed_out' ? null : 'lumine@example.com', auto_backup: options.cloud !== 'signed_out',
  last_backup: null, last_error: options.cloud === 'expired' ? 'Google ended the sign-in. Sign in again to go on.' : null
};
const iso = (daysAgo: number) => new Date(world.now - daysAgo * 86_400_000).toISOString();
let backups: T.CloudBackup[] = [
  { id: 'backup-3', created: iso(1), size: 48_213, device: 'Living room PC', this_device: true, pulls: 3600 },
  { id: 'backup-2', created: iso(8), size: 47_020, device: 'Laptop', this_device: false, pulls: 3410 },
  { id: 'backup-1', created: iso(190), size: 31_877, device: '', this_device: false, pulls: null }
];
const safetyCopy = (created: string, size: number, reason: T.SafetyCopy['reason'], pulls: number | null): T.SafetyCopy =>
  ({ id: `wishtory-${created.slice(0, 19).replace(/[-:]/g, '')}Z-${reason}`, created: `${created.slice(0, 19)}Z`, size, pulls, reason });
// The second holds almost nothing, and the last cannot be read any more: both must be told from a good one.
let copies: T.SafetyCopy[] = [
  safetyCopy(iso(3), 1_482_752, 'delete_account', 3410), safetyCopy(iso(30), 1_310_720, 'upgrade', 3120), safetyCopy(iso(75), 24_576, 'clear', 10), safetyCopy(iso(120), 917_504, 'restore', null)
];
let notice: T.UpgradeNotice | null = options.upgraded
  ? { pulls_saved_twice: options.upgraded, pulls_maybe_twice: 0, pulls_brought_back: 0, pulls_without_rarity: 0, safety_copy_id: copies[1].id } : null;
/** The last import, until something else is saved. */
let imported: T.LastImport | null = null;
let nextImport = 0;
let importing: { id: number; state: 'reading' | 'saving' | 'stopped' } | null = null;
let logs: T.LogEntry[] = [];
let cancelled = false;
const allPulls = () => world.accounts.reduce((n, a) => n + a.summary.pull_count, 0);

const manual = new Map<string, World['accounts']>();
let copyNumber = 1;

/** A second request in the same second gets a new file name. */
const keepCopy = (reason: T.SafetyCopy['reason']): T.SafetyCopy => {
  const copy = safetyCopy(new Date().toISOString(), 1_482_752, reason, allPulls());
  if (copies.some(c => c.created === copy.created)) copy.id += `-${++copyNumber}`;
  copies = [copy, ...copies];
  if (reason === 'manual') {
    manual.set(copy.id, world.accounts.map(account => account.copy()));
  } else {
    let automatic = 0;
    copies = copies.filter(c => c.reason === 'manual' || ++automatic <= 5);
    imported = null;
  }
  return copy;
};

/** The history link is checked but never repeated, logged or kept, like in the core. */
async function refresh(game: T.GameId, onEvent: (event: T.RefreshEvent) => void) {
  cancelled = false;
  const step = options.slow ? 700 : 40;
  onEvent({ kind: 'progress', message: 'Found the history page in the game’s cache…', progress: null });
  await wait(step);
  const list = pools[game].filter((r) => r.key !== 'beginner').slice(0, 4);
  for (const [i, pool] of list.entries()) {
    if (cancelled) return onEvent({ kind: 'cancelled' });
    onEvent({ kind: 'progress', message: `Reading ${pool.label}…`, progress: { pool_label: pool.label, pool_index: i, pool_count: list.length, pulls: i * 60 } });
    await wait(step);
  }
  if (cancelled) return onEvent({ kind: 'cancelled' });
  // An ordinary refresh only adds pulls; before it removes some, the history is kept as it was.
  const safety_copy_id = world.repeats ? keepCopy('refresh').id : null;
  imported = null;
  onEvent({ kind: 'finished', summary: { ...world.refreshed(game).makeTenPull(), safety_copy_id } });
}

async function importHistory(onProgress?: ImportChannel): Promise<T.ImportSummary | null> {
  if (importing) return refuse('Another file is still being imported. Wait for it to finish or cancel it first.');
  const id = ++nextImport;
  importing = { id, state: 'reading' };
  try {
    if (onProgress) {
      for (const rows of [0, 60, 124]) {
        onProgress.onmessage({ kind: 'reading', id, bytes: rows ? 30_000 : 0, rows });
        await wait(options.slow ? 600 : 60);
        if (importing.state === 'stopped') return null;
      }
    }
    importing.state = 'saving';
    onProgress?.onmessage({ kind: 'saving', id, rows: 124 });
    const safety_copy_id = keepCopy('import').id, added = 120;
    imported = { safety_copy_id, created: `${new Date().toISOString().slice(0, 19)}Z`, added };
    return { format: 'UIGF v4.2', accounts: 1, added, skipped: 4, safety_copy_id, warnings: [
      '4 pulls had no time.', '2 items are not in the game catalog yet and were saved by name.'
    ] };
  } finally {
    importing = null;
  }
}

export const handlers: Handlers = {
  window_ready: () => {},
  startup_error: () => {
    if (options.start === 'works' || sessionStorage.getItem('wishtory.mock.started')) return null;
    sessionStorage.setItem('wishtory.mock.started', '1'); // the next start in this window works
    return { code: 'database', message: DAMAGED };
  },
  get_copy_for_damaged_history: () => (options.start === 'fails' ? copies[0] : null),
  replace_damaged_history: () => {},
  game_meta: () => (Object.keys(pools) as T.GameId[]).map((game) => ({ game, pools: pools[game].map(({ key, label }) => ({ key, label })) })),

  list_accounts: () => world.accounts.map((a) => a.summary),
  set_account_nickname: (args) => {
    const name = args.nickname.trim();
    if ([...name].length > 40) refuse('A nickname can be at most 40 characters.');
    if (/[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/u.test(name)) refuse('A nickname cannot contain control or invisible characters.');
    accountOf(args).nickname = name;
  },
  delete_account: (args) => {
    const gone = accountOf(args);
    keepCopy('delete_account');
    world.accounts = world.accounts.filter((a) => a !== gone);
  },
  clear_all_history: () => {
    const pulls = allPulls();
    keepCopy('clear');
    world.accounts = [];
    return pulls;
  },
  create_safety_copy: () => {
    if (!world.accounts.length) refuse('There is no history to copy yet. Refresh a game or import a file first.');
    return keepCopy('manual');
  },
  list_safety_copies: () => copies,
  restore_safety_copy: ({ id }) => {
    const copy = copies.find((c) => c.id === id) ?? refuse('That safety copy no longer exists.', 'file');
    if (copy.pulls === null) refuse('That safety copy is damaged and cannot be read. Choose another one.', 'file');
    keepCopy('restore');
    world.accounts = manual.get(id)?.map(account => account.copy()) ?? new World({ ...options, accounts: 'some' }).accounts;
  },
  open_safety_folder: () => {},
  get_upgrade_notice: () => notice,
  dismiss_upgrade_notice: () => { notice = null; },

  get_pity: (args) => accountOf(args).analysis.pity(),
  answer_gap: (args) => {
    if (!accountOf(args).answerGap(args, args.missing)) refuse('Something has been saved meanwhile, and what is known about this time may have changed. Look at the counters again.');
  },
  get_pool_stars: (args) => accountOf(args).analysis.stars(args.pool, args.rank),
  get_history: (args) => accountOf(args).analysis.history(),
  get_insights: (args) => accountOf(args).analysis.insights(),
  plan_pulls: ({ pool, copies: n, ...of }) => {
    const most = mostCopies(pool);
    if (n < 1 || n > most) refuse(most === 1 ? 'This warp makes only one 5★ certain. Choose 1 copy.' : `Choose between 1 and ${most} copies.`);
    return accountOf(of).analysis.plan(pool, n);
  },

  refresh_from_game: ({ game, onEvent }) => refresh(game, (e) => onEvent.onmessage(e)),
  fetch_history: ({ game, url, onEvent }) => (/^https:\/\/\S+authkey=/.test(url)
    ? refresh(game, (e) => onEvent.onmessage(e))
    : onEvent.onmessage({ kind: 'failed', error: { code: 'invalid_url', message: 'That is not a history link. Copy the whole address, starting with https://.' } })),
  cancel_refresh: () => { cancelled = true; },

  discover_games: () => (['genshin', 'star_rail', 'zenless'] as const).map((game) => (game === 'zenless'
    ? { game, found: false, log_path: null, data_dir: null }
    : { game, found: true, log_path: `/home/you/Games/${game}/output_log.txt`, data_dir: `/home/you/Games/${game}` })),
  get_game_locations: () => locations,
  set_game_locations: ({ locations: list }) => (locations = { ...locations, locations: list }),

  get_catalog: () => ({ ...catalog, catalog_version: status.components.catalog }),
  get_banners: ({ game, timezone }) => ({ banners_version: status.components.banners, generated_at: status.generated_at, banners: bannersFor(world.banners, game, timezone) }),
  get_catalog_status: () => status,
  // The core asks the network at most once a day by itself, so the quiet check at start finds nothing; the button does.
  check_catalog: ({ force }) => {
    if (force) status = { ...status, last_check: Math.floor(Date.now() / 1000) };
    return { status: force && status.waiting ? 'needs_review' : 'up_to_date', message: null };
  },
  get_catalog_review: () => status.waiting && {
    version: status.waiting.version, current_version: status.version, generated_at: status.waiting.generated_at, changes, fingerprint: 'mock',
    accounts: world.accounts.slice(0, 1).map(({ summary: a }) => ({ game: a.game, uid: a.uid, nickname: a.nickname, pulls: a.pull_count, affected: 1, listed: 1 })),
    total_affected: 1, not_listed: 0, dismissed: status.waiting.dismissed
  },
  get_impact_page: ({ game, uid, offset }) => (offset > 0 ? [] : [{
    game, uid, pull_id: '1', time: '2026-01-20 18:22:10', item_id: '10000149', name: 'Anastasya', rank: 5, banner_before: null, banner_after: null,
    result_before: 'win', result_after: 'win', pity_before: 74, pity_after: 74, shown_before: { name: 'Anastasia', rarity: 5 }, shown_after: { name: 'Anastasya', rarity: 5 },
    reasons: [{ text: 'The item was renamed.', change_ids: ['items:hk4e:rename'] }]
  }]),
  apply_catalog: ({ version }) => {
    if (status.waiting?.version !== version) return { applied: false, stale: true };
    applied = [{ version, applied_at: Math.floor(Date.now() / 1000), automatic: false, affected_pulls: 1, changes_total: changes.length, changes }, ...applied];
    status = { ...status, version, generated_at: status.waiting.generated_at, components: { ...status.components, catalog: status.components.catalog + 1 }, waiting: null };
    return { applied: true, stale: false };
  },
  dismiss_catalog: () => { if (status.waiting) status = { ...status, waiting: { ...status.waiting, dismissed: true } }; },
  get_catalog_history: () => applied,
  set_catalog_auto_apply: ({ enabled }) => { status = { ...status, auto_apply: enabled }; return enabled; },

  import_file: () => importHistory(),
  import_with_progress: ({ onProgress }) => importHistory(onProgress),
  cancel_import: ({ id }) => {
    if (importing?.id !== id || importing.state !== 'reading') return false;
    importing.state = 'stopped';
    return true;
  },
  get_last_import: () => imported,
  undo_import: ({ id }) => {
    if (imported?.safety_copy_id !== id) refuse('Something else has been saved since this import, so it cannot be undone on its own any more. The history from before it is among the safety copies in Settings.');
    keepCopy('restore');
  },
  // Paimon.moe does not know the newest items, so a file for it leaves their pulls out.
  export_file: ({ format, game, uid }) => {
    const pulls = world.accounts.filter((a) => (!game || a.game === game) && (!uid || a.uid === uid)).reduce((n, a) => n + a.summary.pull_count, 0);
    const left_out = format === 'paimon' ? Math.min(3, pulls) : 0;
    return { pulls: pulls - left_out, left_out };
  },

  cloud_status: () => cloud,
  cloud_sign_in: ({ passphrase }) => {
    if ([...passphrase].length < 10) refuse('Choose a backup passphrase of at least 10 characters.');
    return (cloud = { ...cloud, state: 'ready', account: 'lumine@example.com', last_backup: backups[0]?.created ?? null, last_error: null });
  },
  cloud_cancel: () => {},
  cloud_set_passphrase: ({ passphrase, startOver }) => {
    if (!startOver && passphrase.includes('wrong')) refuse('That passphrase does not open your newest backup.');
    return (cloud = { ...cloud, state: 'ready', last_error: null });
  },
  cloud_sign_out: ({ deleteBackups }) => {
    if (deleteBackups) backups = [];
    return (cloud = { ...cloud, state: 'signed_out', account: null, auto_backup: false });
  },
  cloud_set_auto_backup: ({ enabled }) => (cloud = { ...cloud, auto_backup: enabled }),
  cloud_backup_now: () => {
    const backup: T.CloudBackup = { id: `backup-${backups.length + 1}`, created: new Date().toISOString(), size: 48_213, device: 'Living room PC', this_device: true, pulls: allPulls() };
    backups = [backup, ...backups];
    cloud = { ...cloud, last_backup: backup.created, last_error: null };
    return backup;
  },
  cloud_backup_if_due: () => null,
  cloud_list_backups: () => backups,
  cloud_restore: () => ({ format: 'Wishtory backup', accounts: world.accounts.length, added: 0, skipped: 660, warnings: [], safety_copy_id: null }),

  get_about: () => ({
    name: 'Wishtory', version: '0.8.1', description: 'Track your wish history, pity and 50/50 results.', copyright: '© Wishtory contributors', license: 'MIT',
    disclaimers: ['Wishtory is an independent client and is not affiliated with HoYoverse.'],
    repository: 'https://github.com/Pylxyr/Wishtory', releases: 'https://github.com/Pylxyr/Wishtory/releases', issues: 'https://github.com/Pylxyr/Wishtory/issues',
    groups: [{ title: 'Data', note: 'Catalog data and pictures come from community projects.', credits: [{ name: 'Enka.Network', role: 'Item data and pictures', url: 'https://enka.network', license: 'Public API' }] }]
  }),
  check_app_update: () => ({ current: '0.8.1', latest: '0.9.0', available: true, url: 'https://github.com/Pylxyr/Wishtory/releases/tag/v0.9.0', prerelease: false, published_at: iso(2) }),
  open_external: () => {},
  set_logging_enabled: ({ enabled }) => { logs = enabled ? [{ seq: 1, time: '12:00:01', level: 'info', source: 'app', message: 'Mock backend: nothing is really read or sent.' }] : []; },
  get_logs: () => logs,
  clear_logs: () => { logs = []; }
};

export const invoke: Invoke = async <C extends Command>(command: C, args: Args<C>): Promise<Result<C>> => {
  (hooks.__wishtoryCalls ??= []).push({ cmd: command, args });
  await wait(delay(args));
  const real = async () => (handlers[command] as (a: Args<C>) => Result<C> | Promise<Result<C>>)(args);
  const replaced = hooks.__wishtoryMock?.[command] as ((a: Args<C>, real: () => Promise<Result<C>>) => Result<C> | Promise<Result<C>>) | undefined;
  // A copy, as it is after crossing from Rust, so a page that counts on getting the same object again is caught.
  return structuredClone(await (replaced ? replaced(args, real) : real()));
};
