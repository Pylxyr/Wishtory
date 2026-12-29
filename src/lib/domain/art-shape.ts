/**
 * What sort of picture an address leads to, which decides how it stands on a page:
 * - `painting`: a figure in painted scenery that ends in the artist's own brush strokes
 * - `figure`: a figure cut out along its outline
 * - `thing`: a weapon or a light cone in full size
 * - `small`: a portrait or an icon, too small to stand large
 */
export type ArtShape = 'painting' | 'figure' | 'thing' | 'small';

export function artShape(url: string): ArtShape {
  if (/\/UI_Gacha_AvatarImg_|\/AvatarDrawCard\/|\/characters\/full\//.test(url)) return 'painting';
  if (/\/zzz\/IconRole\d/.test(url)) return 'figure';
  return /\/UI_Gacha_EquipIcon_|\/LightConeMaxFigures\//.test(url) ? 'thing' : 'small';
}

/** Whether a portrait is a round picture with nothing in its corners, which has to be made larger to fill a square place. */
export const isRound = (url: string): boolean => /\/AvatarRoundIcon\/|\/IconRoleCircle/.test(url);
