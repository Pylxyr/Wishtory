/** The last of some rising numbers that is not above `value`, as its place among them; -1 when all are. */
export function lastUpTo(rising: ArrayLike<number>, value: number): number {
  let low = 0, high = rising.length;
  while (low < high) {
    const mid = (low + high) >> 1;
    if (rising[mid] <= value) low = mid + 1; else high = mid;
  }
  return low - 1;
}
