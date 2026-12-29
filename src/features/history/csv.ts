import type { HistoryTable, PullOutcome } from '../../lib/backend/types.gen';
import { csvRow } from '../../lib/domain/csv';
import { ROW, type HistoryLayout } from '../../lib/domain/history';

const RESULT: Record<PullOutcome, string> = { win: 'Won', loss: 'Lost', guaranteed: 'Guaranteed' };
/** Rows written in one go. All of 50,000 at once would hold up the window for longer than a person notices. */
const AT_ONCE = 2_000;

/** The pulls that are listed, newest first, for a spreadsheet. */
export async function historyCsv(table: HistoryTable, { kinds, refs }: Pick<HistoryLayout, 'kinds' | 'refs'>): Promise<string> {
  const minimum = new Set(table.pity_at_least);
  const doubtful = new Set(table.maybe_twice);
  const header = ['Time', 'Item', 'Kind', 'Rank', 'Pool', 'Banner', 'Pity', 'Pity is a minimum', 'Result'];
  if (doubtful.size) header.push('Possible repeat');
  const lines = [csvRow(header)];
  for (let r = 0; r < kinds.length; r++) {
    if (r % AT_ONCE === AT_ONCE - 1) await new Promise((next) => setTimeout(next));
    if (kinds[r] < ROW.three) continue;
    const i = refs[r], item = table.items[table.item[i]], banner = table.banners[table.banner[i]], outcome = table.outcome[i];
    const cells = [table.time[i], item.name, item.kind, item.rank_is_known ? item.rank : '', banner.pool_label,
      banner.name ?? '', table.pity[i] ?? '', minimum.has(i) ? 'yes' : '', outcome ? RESULT[outcome] : ''];
    if (doubtful.size) cells.push(doubtful.has(i) ? 'yes' : '');
    lines.push(csvRow(cells));
  }
  return lines.join('\n');
}

/** Puts it on the clipboard. The text is still being written when the browser asks, which it only does right after a click. */
export async function copyText(text: Promise<string>): Promise<void> {
  if (typeof ClipboardItem === 'undefined') return navigator.clipboard.writeText(await text);
  await navigator.clipboard.write([new ClipboardItem({ 'text/plain': text.then((t) => new Blob([t], { type: 'text/plain' })) })]);
}
