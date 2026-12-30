import table from '../../data/icons.json';

/** The wiki's addresses say nothing about what they show, so the table they come from does. */
const bangboo = new Set<string>(Object.values(table.zenless_wiki.bangboo));
const things = new Set<string>([...bangboo, ...Object.values(table.zenless_wiki.engines)]);

/**
 * What sort of picture an address leads to, which decides how it stands on a page:
 * - `painting`: a figure in painted scenery that ends in the artist's own brush strokes
 * - `figure`: a figure cut out along its outline
 * - `thing`: a weapon, a light cone or a Bangboo in full size, of which what is there fills the place
 * - `small`: a portrait or an icon, too small to stand large
 */
export type ArtShape = 'painting' | 'figure' | 'thing' | 'small';

export function artShape(url: string): ArtShape {
  if (/\/UI_Gacha_AvatarImg_|\/AvatarDrawCard\/|\/characters\/full\//.test(url)) return 'painting';
  if (/\/zzz\/IconRole\d/.test(url)) return 'figure';
  return things.has(url) || /\/UI_Gacha_EquipIcon_|\/LightConeMaxFigures\//.test(url) ? 'thing' : 'small';
}

/** Whether a picture is a figure of any proportions, which a square place has to show whole instead of filling itself with it. */
export const isWhole = (url: string): boolean => bangboo.has(url);

/** Whether a portrait is a round picture with nothing in its corners, which has to be made larger to fill a square place. */
export const isRound = (url: string): boolean => /\/AvatarRoundIcon\/|\/IconRoleCircle/.test(url);
