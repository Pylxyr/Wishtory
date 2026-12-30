// What the two sources for Zenless say: HoYoverse's wiki (names, ranks, pictures) and UIGF (the numbers of the game, MIT).
// Neither is promised to anybody, so nothing here throws a run off course: what cannot be read or told is reported.
//
// A request carries only what the wiki asks for. What comes back is data: a name, a rank, the address of a picture.

const LIST = 'https://sg-wiki-api.hoyolab.com/hoyowiki/zzz/wapi/get_entry_page_list';
const PAGE = 'https://sg-wiki-api-static.hoyolab.com/hoyowiki/zzz/wapi/entry_page';
const NUMBERS = 'https://api.uigf.org/dict/zzz/all.json';
/** The wiki's numbers for its menus. */
export const MENUS = { agents: '8', engines: '11', bangboo: '15' };
/** English first: it names the items. The others fill what it leaves out, which is a name, a rank or a number here and there. */
const LANGUAGES = ['en-us', 'zh-cn', 'zh-tw', 'ja-jp', 'ko-kr', 'de-de', 'es-es', 'fr-fr', 'id-id', 'pt-pt', 'ru-ru', 'th-th', 'vi-vn'];
const AT_ONCE = 3, PER_PAGE = 30, MOST_PAGES = 20;

/** Ranks the wiki has wrong, by the game's number, each with why. 4 is A, 5 is S. */
const RANKS_BY_HAND = {
  // Pom-Pom is A-Rank in the game, as Game8 and Icy Veins say too. The wiki's own page says S.
  54025: 4
};
const RANKS = { A: 4, S: 5 };

/** A name without what writers differ in: case, punctuation, spaces and the accents of Latin letters. */
export const fold = (name) => String(name).normalize('NFKD').replace(/[\u0300-\u036f]/g, '').normalize('NFKC')
  .replace(/[^\p{L}\p{M}\p{N}]/gu, '').toLowerCase();

const isName = (value) => typeof value === 'string' && value.trim().length > 0 && value.length <= 160 && !/\p{Cc}/u.test(value);

async function answer(url, fetchImpl, init = {}) {
  const response = await fetchImpl(url, { ...init, signal: AbortSignal.timeout(20_000) });
  if (!response.ok) throw new Error(`HTTP ${response.status} from ${new URL(url).host}`);
  return response.json();
}

const wikiHeaders = (language) => ({ 'x-rpc-language': language, 'x-rpc-wiki_app': 'zzz', referer: 'https://wiki.hoyolab.com/' });

/** Every entry of one menu in one language: `{ page, name, picture, ranks }`. */
export async function listEntries(menu, language = 'en-us', fetchImpl = fetch) {
  const all = [];
  for (let page = 1; page <= MOST_PAGES; page++) {
    const body = await answer(LIST, fetchImpl, {
      method: 'POST', headers: { ...wikiHeaders(language), 'content-type': 'application/json' },
      body: JSON.stringify({ filters: [], menu_id: menu, page_num: page, page_size: PER_PAGE, use_es: true })
    });
    const list = body?.data?.list;
    if (body?.retcode !== 0 || !Array.isArray(list)) throw new Error(`the wiki answers no list (${body?.message ?? 'no message'})`);
    all.push(...list);
    if (list.length < PER_PAGE || all.length >= Number(body.data.total)) {
      return all.filter((e) => /^\d+$/.test(e?.entry_page_id) && isName(e.name)).map((e) => ({
        page: e.entry_page_id, name: e.name.trim(), picture: String(e.icon_url ?? '').trim(), ranks: e.filter_values?.bangboo_rarity?.values ?? []
      }));
    }
  }
  throw new Error('the list of the wiki does not end');
}

/** The rank that an item's own page states, or null. What the wiki calls the field depends on the language, so its value is read. */
async function rankOfPage(page, fetchImpl) {
  try {
    const body = await answer(`${PAGE}?entry_page_id=${page}`, fetchImpl, { headers: wikiHeaders('en-us') });
    const info = body.data.page.modules.flatMap((m) => m.components).find((c) => c.component_id === 'baseInfo');
    const stated = JSON.parse(info.data).list.flatMap((field) => field.value ?? [])
      .map((value) => String(value).replace(/<[^>]*>/g, '').trim()).filter((value) => value in RANKS);
    return new Set(stated).size === 1 ? stated[0] : null;
  } catch { return null; }
}

/** The numbers of all Bangboo by every name UIGF has for them, and their English names by number. */
async function bangbooNumbers(fetchImpl) {
  const languages = await answer(NUMBERS, fetchImpl);
  const byName = new Map(), english = new Map();
  for (const [language, names] of Object.entries(languages ?? {})) {
    for (const [name, number] of Object.entries(names ?? {})) {
      // Bangboo have numbers of their own, which is how the agent Robin and the Bangboo Robin stay two.
      if (!Number.isInteger(number) || number < 53000 || number >= 55000) continue;
      const key = fold(name), id = String(number);
      byName.set(key, (byName.get(key) ?? new Set()).add(id));
      if (language === 'en' && isName(name)) english.set(id, name.trim());
    }
  }
  if (!byName.size) throw new Error('UIGF answers without a single Bangboo');
  return { byName, english };
}

/**
 * Every Bangboo the wiki lists: `{ id, name, fallback, rarity, picture }`. `id` is the game's number or null, `name` the wiki's
 * English one or null, `fallback` UIGF's, `rarity` 4, 5 or null, `picture` the address of the wiki or "". `problems` says in words
 * what could not be read. Without the numbers or the English list there is nothing to go by, and `bangboo` is empty.
 */
export async function loadBangboo({ fetchImpl = fetch } = {}) {
  const problems = [];
  try {
    const numbers = await bangbooNumbers(fetchImpl);
    const lists = {};
    for (let at = 0; at < LANGUAGES.length; at += AT_ONCE) {
      await Promise.all(LANGUAGES.slice(at, at + AT_ONCE).map(async (language) => {
        try { lists[language] = await listEntries(MENUS.bangboo, language, fetchImpl); } catch (e) {
          if (language === 'en-us') throw e;
          problems.push(`The wiki's list in ${language} could not be read: ${e.message}`);
        }
      }));
    }
    if (!lists['en-us'].length) throw new Error('the wiki lists no Bangboo');
    const pages = new Map();
    for (const language of LANGUAGES) for (const entry of lists[language] ?? []) {
      const one = pages.get(entry.page) ?? { name: null, names: [], ranks: new Set(), picture: '' };
      if (language === 'en-us') one.name = entry.name;
      one.names.push(entry.name);
      for (const rank of entry.ranks) if (rank in RANKS) one.ranks.add(rank);
      one.picture ||= entry.picture;
      pages.set(entry.page, one);
    }
    const bangboo = [];
    for (const [page, { name, names, ranks, picture }] of pages) {
      const ids = new Set(names.flatMap((each) => [...numbers.byName.get(fold(each)) ?? []]));
      const id = ids.size === 1 ? [...ids][0] : null;
      let rarity = RANKS_BY_HAND[id] ?? (ranks.size === 1 ? RANKS[[...ranks][0]] : null);
      // A page is only asked for one that would be added with it.
      if (!rarity && id) rarity = RANKS[await rankOfPage(page, fetchImpl)] ?? null;
      bangboo.push({ id, name, fallback: numbers.english.get(id) ?? null, rarity, picture, called: name ?? numbers.english.get(id) ?? names[0] });
    }
    // One number twice would be one item with two names.
    const twice = new Set(bangboo.map((b) => b.id).filter((id, at, all) => id && all.indexOf(id) !== at));
    for (const one of bangboo) if (twice.has(one.id)) one.id = null;
    return { bangboo, problems };
  } catch (e) {
    return { bangboo: [], problems: [...problems, `The Bangboo were not updated: ${e.message}`] };
  }
}
