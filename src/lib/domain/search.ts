/** Text as it is compared: lower case, without accents, apostrophes or other punctuation. "Lion’s Roar" becomes "lions roar". */
export const fold = (text: string): string =>
  text.normalize('NFKD').replace(/[\p{M}'’ʼ`]/gu, '').toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ' ').trim();

/**
 * Whether every word of `query` occurs in `folded` (text that went through `fold`). An empty query matches everything.
 * Fold each distinct name once and keep it: that is what makes searching 50,000 pulls instant.
 */
export function matcher(query: string): (folded: string) => boolean {
  const words = fold(query).split(' ').filter(Boolean);
  return (folded) => words.every((w) => folded.includes(w));
}
