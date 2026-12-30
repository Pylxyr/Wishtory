import { ROW, type HistoryIndex, type HistoryLayout } from '../../lib/domain/history';

/** A history as it is listed. */
export interface Listed { index: HistoryIndex; layout: HistoryLayout }

/**
 * The row of `now` that stands for row `from` of `before`, after new pulls came: the same pull, or where that one is gone, the
 * next older one that is still listed. A line about missing pulls has no id, so the first pull from there on counts.
 * null when none of them is listed any more.
 */
export function sameRow(before: Listed, now: Listed, from: number): number | null {
  const { kinds, refs } = before.layout;
  for (let r = from; r < kinds.length; r++) {
    if (kinds[r] < ROW.three) continue;
    const pull = now.index.table.id.indexOf(before.index.table.id[refs[r]]);
    if (pull < 0) continue;
    const row = now.layout.refs.findIndex((ref, at) => ref === pull && now.layout.kinds[at] >= ROW.three);
    if (row >= 0) return row;
  }
  return null;
}
