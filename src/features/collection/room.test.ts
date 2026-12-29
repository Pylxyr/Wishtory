import { expect, test } from 'vitest';
import { arrange } from './room';

// The room of a page in rem, as the windows people use give it.
test.each([
  ['640 by 480', 34, 22, 'over'], ['490 by 800, a zoomed one', 26, 41, 'over'], ['a quarter of 1080p', 52, 26, 'beside'], ['half of 1080p', 52, 56, 'beside'],
  ['1440 by 900', 80, 49, 'beside'], ['5120 by 1440', 257, 64, 'beside'], ['1080 by 1920', 59, 112, 'above'], ['4K on its side', 116, 213, 'above']
])('%s', (_, width, height, how) => { expect(arrange(width, height)).toBe(how); });
