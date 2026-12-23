// Tracks the banner schedule that Paimon.moe publishes and drafts what the banner list is missing.
//
//   node scripts/track-banners.mjs [--previous old-catalog.json] [--report banners-report.md] [--sources sources.json]
//
// --sources is the file update-catalog.mjs wrote with --report: its warnings are put into the report, and a
// Paimon.moe list that cannot be read here is added to its failures. One unreadable list does not stop the other.
//
// Only Genshin Impact has a machine-readable public schedule, so the draft covers its character and weapon
// events (Paimon.moe's `characters` and `weapons` lists; the Chronicled Wish list is not tracked).
// For every game it also lists 5-star characters that are new in the item catalog (compared with
// --previous) and still need a banner entry. Existing entries are never rewritten: differences are only
// reported, because the list was checked by hand against HoYoverse's notices.
import { readFile, writeFile } from 'node:fs/promises';
import { plain } from './markdown.mjs';
import { fetchRetry } from './net.mjs';

const PAIMON_BANNERS = 'https://raw.githubusercontent.com/MadeBaruna/paimon-moe/main/src/data/banners.js';
// The first update whose windows were checked against the official schedule. Earlier rows are left alone.
const FROM = '2023-07-05';

const field = (block, key) => {
  const re = new RegExp(String.raw`(?:^|\s)${key}:\s*(?:'((?:\\.|[^'\\])*)'|"((?:\\.|[^"\\])*)")`);
  const m = re.exec(block);
  return m ? (m[1] ?? m[2]).replace(/\\(.)/g, '$1') : null;
};

// Reads the data without running it: Paimon.moe's file is a JavaScript module, and a download must
// never be executed with a write token in reach. `section` is `characters` or `weapons`.
export function parsePaimonEvents(text, section) {
  const start = text.indexOf(`${section}: [`);
  if (start < 0) throw new Error(`Paimon.moe banner data has no ${section} list.`);
  const end = text.indexOf('\n  ],', start);
  if (end < 0) throw new Error('Paimon.moe banner data changed shape.');
  const body = text.slice(start, end).split('\n').filter((line) => !line.trim().startsWith('//')).join('\n');
  const rows = [];
  for (const [block] of body.matchAll(/\{[^{}]*\}/g)) {
    const featuredList = /(?:^|\s)featured:\s*\[([^\]]*)\]/.exec(block)?.[1] ?? '';
    const row = {
      name: field(block, 'name'),
      start: field(block, 'start'),
      end: field(block, 'end'),
      version: field(block, 'version'),
      featured: (featuredList.match(/'[^']*'|"[^"]*"/g) ?? []).map((s) => s.slice(1, -1)),
    };
    if (row.name && row.start && row.end && row.featured.length) rows.push(row);
  }
  if (!rows.length) throw new Error(`Paimon.moe banner data held no ${section} events.`);
  return rows;
}
export const parsePaimonCharacters = (text) => parsePaimonEvents(text, 'characters');
export const parsePaimonWeapons = (text) => parsePaimonEvents(text, 'weapons');

const shiftDay = (date, days) => {
  const d = new Date(`${date}T00:00:00Z`);
  d.setUTCDate(d.getUTCDate() + days);
  return d.toISOString().slice(0, 10);
};
const dayBefore = (date) => shiftDay(date, -1);
const isLaunch = (row) => row.start.split(' ')[1]?.startsWith('06:00') ?? false;

// Paimon.moe opens an update's first phase at 06:00 (the start of the update maintenance; the game is
// playable again around 10:00 to 11:00) and the second at 18:00. The list uses the conventions in
// docs/game-catalog-updates.md: the first phase is listed from 15:00 the day before, and a phase ends at
// 17:59:59 (the next phase opens at 18:00) or 14:59:59.
//
// `launchDates` holds the days on which Paimon.moe opens an update's first phase. HoYoverse's event wish
// notices end the last phase of every update at 14:59 on the day before the next update opens (checked
// for 3.8 and 6.0 "Luna I", the two that Paimon.moe lists ending at 17:59:59). A 17:59:59 end on the day
// before a launch is therefore a Paimon.moe error, and is read as 14:59:59.
export function toWindow(row, launchDates = new Set()) {
  const [startDate, startTime] = row.start.split(' ');
  const [endDate, endTime] = row.end.split(' ');
  const launch = startTime.startsWith('06:00');
  if (!launch && !startTime.startsWith('18:00')) return null;
  if (!/^(14|17):59:/.test(endTime)) return null;
  let end = `${endDate} ${endTime.slice(0, 6)}59`;
  if (end.endsWith('17:59:59') && launchDates.has(shiftDay(endDate, 1))) end = `${endDate} 14:59:59`;
  return {
    start: launch ? `${dayBefore(startDate)} 15:00:00` : `${startDate} 18:00:00`,
    end,
  };
}

// `pool` is `character` or `weapon`: the two kinds of event Paimon.moe lists, which follow the same windows.
export function trackBanners(upstream, ours, items, pool = 'character') {
  const idByKey = new Map(
    items.filter((i) => i.game === 'hk4e' && i.kind === pool && i.paimon_key).map((i) => [i.paimon_key, i.id]),
  );
  const have = new Map(ours.filter((b) => b.game === 'hk4e' && b.pool === pool).map((b) => [b.id, b]));
  const lastStart = [...have.values()].map((b) => b.start).sort().at(-1) ?? '';
  const added = [];
  const problems = [];
  const launchDates = new Set(upstream.filter(isLaunch).map((row) => row.start.slice(0, 10)));
  for (const row of upstream) {
    const date = row.start.slice(0, 10);
    if (date < FROM) continue;
    const id = `hk4e-${pool}-${date}`;
    const label = plain(`${row.name} (${date})`);
    const window = toWindow(row, launchDates);
    if (!window) {
      problems.push(`${label}: Paimon.moe lists times this check does not recognise (${plain(row.start)} to ${plain(row.end)}).`);
      continue;
    }
    const unmapped = row.featured.filter((key) => !idByKey.has(key));
    if (unmapped.length) {
      problems.push(`${label}: the item catalog has no entry for ${unmapped.map(plain).join(', ')}. Update the item catalog first.`);
      continue;
    }
    const featured = row.featured.map((key) => idByKey.get(key));
    const mine = have.get(id);
    if (!mine) {
      if (window.start > lastStart) {
        added.push({ id, game: 'hk4e', pool, name: row.name, start: window.start, end: window.end, featured_5: featured });
      } else {
        problems.push(`${label}: Paimon.moe has this event but the banner list does not.`);
      }
      continue;
    }
    const diff = [];
    if ([...mine.featured_5].sort().join() !== [...featured].sort().join()) diff.push(`featured ${mine.featured_5.join('/')} against ${featured.join('/')}`);
    if (mine.start !== window.start) diff.push(`start ${mine.start} against ${plain(window.start)}`);
    if (mine.end !== window.end) diff.push(`end ${mine.end} against ${plain(window.end)}`);
    if (diff.length) problems.push(`${label}: the banner list differs from Paimon.moe (${diff.join('; ')}).`);
  }
  return { added, problems };
}

export function newFiveStarItems(previous, next) {
  const known = new Set(previous.map((i) => `${i.game}:${i.id}`));
  return next.filter((i) => i.kind === 'character' && i.rarity === 5 && !known.has(`${i.game}:${i.id}`));
}

export function newFiveStars(previous, next) {
  return newFiveStarItems(previous, next).map((i) => `${i.name} (${i.game})`);
}

// ---- What can be said about the games that have no public schedule -------------------------------------
//
// Zenless Zone Zero's windows follow each other without a gap (checked against every row in the list), so
// the next window opens the second the last one ends. Their length is the guess: lately they alternate
// between one that opens at 12:00:00 and runs 20 days to 14:59:59, and one that opens at 15:00:00 and runs
// 22 days to 11:59:59, but older ones ran anywhere from 12 to 38 days. A draft built from this is therefore
// only a starting point, and is labelled as one.
//
// Honkai: Star Rail's windows are not drafted at all: their lengths vary, and a new version has opened
// between 0 and 20 hours after the previous window ended, so neither end can be inferred.
const clockPlus = (clock, seconds) => {
  const d = new Date(`${clock.replace(' ', 'T')}Z`);
  d.setUTCSeconds(d.getUTCSeconds() + seconds);
  return d.toISOString().slice(0, 19).replace('T', ' ');
};

export function nextZenlessWindows(ours, count = 2) {
  let end = ours.filter((b) => b.game === 'nap' && b.pool === 'character').map((b) => b.end).sort().at(-1);
  const windows = [];
  for (let i = 0; end && i < count; i++) {
    const start = clockPlus(end, 1);
    const time = start.slice(11);
    const days = { '12:00:00': 20, '15:00:00': 22 }[time];
    if (!days) break; // an end time this rule does not know: say nothing more rather than guess
    end = `${shiftDay(start.slice(0, 10), days)} ${days === 20 ? '14:59:59' : '11:59:59'}`;
    windows.push({ start, end });
  }
  return windows;
}

const slug = (text) => text.toLowerCase().normalize('NFKD').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
// The list's ids carry the date of the window's first day on the game's calendar: a window that opens at
// 15:00:00 counts from the next day (true of every Zenless row so far).
const idDate = (start) => (start.endsWith('15:00:00') ? shiftDay(start.slice(0, 10), 1) : start.slice(0, 10));

/** Draft Zenless rows for new S-rank agents, in each of the next two windows (which one is not known). */
export function draftZenlessRows(ours, agents, now) {
  const featured = new Set(ours.filter((b) => b.game === 'nap').flatMap((b) => b.featured_5));
  const fresh = agents.filter((a) => !featured.has(a.id));
  const windows = nextZenlessWindows(ours);
  // A list whose last window has already ended is out of date: which window comes next is no longer known.
  if (!fresh.length || !windows.length || windows[0].end <= now) return { windows: [], rows: [], agents: fresh };
  const rows = windows.map((w) =>
    fresh.map((agent) => ({
      id: `nap-character-${idDate(w.start)}${fresh.length > 1 ? `-${slug(agent.name) || agent.id}` : ''}`,
      game: 'nap',
      pool: 'character',
      name: `${agent.name} (banner title to add)`,
      start: w.start,
      end: w.end,
      featured_5: [agent.id],
    })),
  );
  return { windows, rows, agents: fresh };
}

export function scheduleNotes(ours, newItems, now) {
  const notes = [];
  const agents = newItems.filter((i) => i.game === 'nap');
  if (agents.length) {
    const { windows, rows } = draftZenlessRows(ours, agents, now);
    if (rows.length) {
      notes.push(
        [
          '**Zenless Zone Zero: draft entries.** The dates are inferred, not taken from an official source. The list\'s windows run back to back, so the next one opens the second the last one ends, and lately they alternate between 20 and 22 days; older ones ran from 12 to 38 days, so treat each end as a guess and check HoYoverse\'s notice before using a row. Which window an agent is in is not known, so each is offered in both of the next two. The banner titles are not known either, and neither is the W-Engine banner that comes with an agent, so neither is drafted. Paste the right rows after the last `nap-character` row in `catalog/banners.json`.',
          '',
          ...windows.flatMap((w, i) => [`Window ${'AB'[i]}, ${w.start} to ${w.end}:`, '', '```json', ...rows[i].map(rowText), '```', '']),
        ]
          .join('\n')
          .trimEnd(),
      );
    } else if (windows.length === 0) {
      notes.push('**Zenless Zone Zero.** No dates are drafted: the banner list\'s last window has already ended (or ends at a time this check does not know), so the next one cannot be worked out. Add the entry from the official notice.');
    }
  }
  if (newItems.some((i) => i.game === 'hkrpg')) {
    const last = ours.filter((b) => b.game === 'hkrpg' && b.pool === 'character').sort((a, b) => a.end.localeCompare(b.end)).at(-1);
    notes.push(
      `**Honkai: Star Rail.** No dates are drafted: its windows vary in length, and a new version has opened between 0 and 20 hours after the last one ended, so neither end can be inferred.${last ? ` The list's latest window is "${plain(last.name)}", which ends ${last.end}.` : ''} Add the entry from the official notice.`,
    );
  }
  return notes;
}

const rowText = (row) =>
  `    {${['id', 'game', 'pool', 'name', 'start', 'end'].map((k) => `${JSON.stringify(k)}: ${JSON.stringify(row[k])}`).join(', ')}, "featured_5": [${row.featured_5.map((id) => JSON.stringify(id)).join(', ')}]},`;

// Adds each row after the last Genshin row of its own pool (characters and weapons are listed in separate
// blocks), keeping the file's one-event-per-line layout.
export function insertRows(text, rows) {
  if (!rows.length) return text;
  const lines = text.split('\n');
  for (const pool of [...new Set(rows.map((r) => r.pool))]) {
    let last = -1;
    lines.forEach((line, i) => {
      if (line.includes(`"id": "hk4e-${pool}-`)) last = i;
    });
    if (last < 0) throw new Error(`No Genshin ${pool} rows to insert after.`);
    lines.splice(last + 1, 0, ...rows.filter((r) => r.pool === pool).map(rowText));
  }
  return lines.join('\n');
}

export function buildReport({ added, problems, newFives, notes = [] }) {
  const out = [];
  if (added.length) {
    out.push('### Drafted banner events', '', 'Added to `catalog/banners.json` from Paimon.moe. Each needs a check against the official notice before merging.');
    if (added.some((r) => r.pool === 'character')) out.push('', 'A character event also needs the second banner\'s title (the draft has only the first).');
    out.push('');
    for (const row of added) out.push(`- ${row.pool === 'weapon' ? 'Weapon: ' : ''}${plain(row.name)}: ${plain(row.start)} to ${plain(row.end)}`);
    out.push('');
  }
  if (problems.length) {
    out.push('### Needs a look', '', ...problems.map((p) => `- ${p}`), '');
  }
  if (newFives.length) {
    // Everything here, notes included, is copied into the "New 5-star character needs a banner entry" issue when the
    // item update is merged (catalog-automerge.yml takes the text from this heading to the next "### " one), so it
    // must never contain another "### " heading.
    out.push('### New 5-star characters in the item catalog', '', 'Add a banner entry for each when its schedule is announced. Honkai: Star Rail and Zenless Zone Zero have no public schedule to track, so these lists are how new characters get noticed.', '', ...newFives.map((n) => `- ${plain(n)}`), '', ...notes.flatMap((n) => [n, '']));
  }
  return out.length ? `${out.join('\n')}\n` : '';
}

/** Both Genshin lists, each on its own: `upstreamText` null or one list in a new shape leaves the other. */
export function trackAll(upstreamText, list, items) {
  const added = [];
  const problems = [];
  const failures = [];
  for (const [pool, parse] of [['character', parsePaimonCharacters], ['weapon', parsePaimonWeapons]]) {
    if (upstreamText === null) break;
    try {
      const tracked = trackBanners(parse(upstreamText), list, items, pool);
      added.push(...tracked.added);
      problems.push(...tracked.problems);
    } catch (error) {
      failures.push(`The Genshin ${pool} banners were not tracked: ${plain(error.message)}`);
    }
  }
  return { added, problems, failures };
}

async function loadText(url) {
  const { response, body } = await fetchRetry(url, { headers: { 'user-agent': 'Wishtory catalog maintenance' } }, { read: (r) => r.text() });
  if (!response.ok) throw new Error(`Upstream request failed (${response.status}): ${url}`);
  return body;
}

if (import.meta.main) {
  const args = process.argv.slice(2);
  const option = (name) => (args.includes(name) ? args[args.indexOf(name) + 1] : null);
  const bannersPath = 'catalog/banners.json';
  const bannersText = await readFile(bannersPath, 'utf8');
  const catalog = JSON.parse(await readFile('catalog/catalog.json', 'utf8'));
  const previousPath = option('--previous');
  const previous = previousPath ? JSON.parse(await readFile(previousPath, 'utf8')).items : catalog.items;
  const sourcesPath = option('--sources');
  const sources = sourcesPath ? JSON.parse(await readFile(sourcesPath, 'utf8')) : { failures: [], warnings: [] };
  let upstreamText = null;
  try {
    upstreamText = await loadText(PAIMON_BANNERS);
  } catch (error) {
    sources.failures.push(`The Genshin banners were not tracked: ${plain(error.message)}`);
  }
  const tracked = trackAll(upstreamText, JSON.parse(bannersText).banners, catalog.items);
  const { added } = tracked;
  sources.failures.push(...tracked.failures);
  for (const line of tracked.failures) console.log(`::warning::${line}`);
  if (sourcesPath) await writeFile(sourcesPath, `${JSON.stringify(sources)}\n`);
  // Failed sources are not listed here: the workflow has an issue of its own for them.
  const problems = [...sources.warnings, ...tracked.problems];
  if (added.length) await writeFile(bannersPath, insertRows(bannersText, added));
  const newItems = newFiveStarItems(previous, catalog.items);
  const now = new Date().toISOString().slice(0, 19).replace('T', ' ');
  const notes = scheduleNotes(JSON.parse(bannersText).banners, newItems, now);
  const report = buildReport({ added, problems, newFives: newItems.map((i) => `${i.name} (${i.game})`), notes });
  const reportPath = option('--report');
  if (reportPath) await writeFile(reportPath, report);
  console.log(`${added.length} drafted, ${problems.length} to look at.`);
}
