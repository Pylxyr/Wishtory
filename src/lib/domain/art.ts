import table from '../../data/icons.json';
import type { CatalogItem } from '../backend/types.gen';

const ENKA = 'https://enka.network/ui';
const PAIMON = 'https://raw.githubusercontent.com/MadeBaruna/paimon-moe/main/static/images';
type ById = Record<string, string | undefined>;
const { genshin_icons: genshinIcons, zenless_icons: zenlessIcons }: Record<'genshin_icons' | 'zenless_icons', ById> = table;
/** Larger pictures of Zenless in HoYoverse's wiki, whole addresses, from the same table. */
const wiki: Record<'agents' | 'engines' | 'bangboo', ById> = table.zenless_wiki;
const wikiPicture = ({ kind, id }: Pictured) => wiki[kind === 'character' ? 'agents' : kind === 'bangboo' ? 'bangboo' : 'engines'][id];

/** What an address is made of. A catalog item has all of it. */
export type Pictured = Pick<CatalogItem, 'game' | 'id' | 'name' | 'kind' | 'rarity' | 'paimon_key'>;

/**
 * Enka's picture names for a Genshin item, the likeliest first. The bundled table (`scripts/update-icons.mjs`) is a snapshot of
 * Enka's store. For a character that came after it the English name is tried, whole and only its last word: that is right for
 * five in six, and without it the newest ones would only have a small, soft picture until the next version of the app.
 */
function genshinNames(item: Pictured): string[] {
  const known = genshinIcons[item.id];
  if (known || item.kind !== 'character') return known ? [known] : [];
  const words = item.name.normalize('NFD').replace(/[^A-Za-z ]/g, '').split(' ').filter(Boolean).map((word) => word[0].toUpperCase() + word.slice(1));
  return [...new Set([words.join(''), words.at(-1) ?? ''])].filter(Boolean);
}

/**
 * Enka's picture name for a Zenless item. The bundled table is a snapshot of Enka's store, so an item added after the
 * snapshot is not in it; the newest agents and every S-rank W-Engine follow a naming rule, which is tried instead (a
 * wrong guess only costs one failed request). Older agents and A- or B-rank engines have arbitrary names and exist only
 * in the table.
 */
function zenlessName(item: Pictured): string | null {
  const known = zenlessIcons[item.id];
  if (known) return known;
  if (item.kind === 'character') return Number(item.id) >= 1600 ? `IconRoleCircle${item.id}` : null;
  return item.rarity === 5 && /^14\d{3}$/.test(item.id) ? `Weapon_S_${item.id.slice(2)}1` : null;
}

// Ids and names come from downloaded data and end up in an address, so only plain ones are used.
const plainId = (item: Pictured) => /^\d+$/.test(item.id);
const paimonName = (item: Pictured) => (item.paimon_key && /^[a-z0-9_]+$/.test(item.paimon_key) ? item.paimon_key : null);
const some = (...urls: (string | false | null | undefined)[]) => urls.filter((u): u is string => !!u);

/** Addresses of an item's small portrait, best first. */
export function iconUrls(item: Pictured | null | undefined): string[] {
  if (!item || !plainId(item)) return [];
  const character = item.kind === 'character';
  if (item.game === 'hkrpg') return [`${ENKA}/hsr/SpriteOutput/${character ? 'AvatarRoundIcon/Avatar' : 'LightConeMaxFigures'}/${item.id}.png`];
  if (item.game === 'nap') {
    const name = zenlessName(item);
    return some(wikiPicture(item), name && `${ENKA}/zzz/${name}.png`);
  }
  if (item.game !== 'hk4e') return [];
  const names = genshinNames(item), paimon = paimonName(item);
  return character
    ? some(...names.map((name) => `${ENKA}/UI_AvatarIcon_${name}.png`), paimon && `${PAIMON}/characters/${paimon}.png`)
    : some(...names.map((name) => `${ENKA}/UI_EquipIcon_${name}.png`), paimon && `${PAIMON}/weapons/${paimon}.png`);
}

/** Addresses of an item's large artwork, best first; the small portrait is the last resort. */
export function artUrls(item: Pictured | null | undefined): string[] {
  if (!item || !plainId(item)) return [];
  const character = item.kind === 'character';
  if (item.game === 'hkrpg') return some(character && `${ENKA}/hsr/SpriteOutput/AvatarDrawCard/${item.id}.png`, ...iconUrls(item));
  if (item.game === 'nap') {
    const name = zenlessName(item);
    const full = character && name?.startsWith('IconRoleCircle') && name.replace('IconRoleCircle', 'IconRole');
    return some(full && `${ENKA}/zzz/${full}.png`, ...iconUrls(item));
  }
  if (item.game !== 'hk4e') return [];
  const names = genshinNames(item), paimon = paimonName(item);
  return character
    ? some(...names.map((name) => `${ENKA}/UI_Gacha_AvatarImg_${name}.png`), paimon && `${PAIMON}/characters/full/${paimon}.png`, ...iconUrls(item))
    : some(...names.map((name) => `${ENKA}/UI_Gacha_EquipIcon_${name}.png`), ...iconUrls(item));
}
