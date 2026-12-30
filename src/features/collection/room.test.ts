import { expect, test } from 'vitest';
import { arrange, isLow } from './room';

// The room of a page in rem, as the windows people use give it.
test.each([
  ['640 by 480', 34, 22, 'over'], ['490 by 800, a zoomed one', 26, 41, 'over'], ['a quarter of 1080p', 52, 26, 'beside'], ['half of 1080p', 52, 56, 'beside'],
  ['1440 by 900', 80, 49, 'beside'], ['5120 by 1440', 257, 64, 'beside'], ['1080 by 1920', 59, 112, 'above'], ['4K on its side', 116, 213, 'above']
])('%s', (_, width, height, how) => { expect(arrange(width, height)).toBe(how); });

// The room of the stage in rem. Only where its words stand under the picture do they have to make do with little of it.
test.each([
  ['a quarter of 1080p', 19.75, 26.5, true], ['a low wide window', 32.4, 25, true], ['1280 by 720', 26.6, 38.25, false],
  ['a small window, words beside the picture', 34, 22.25, false], ['half of 1080p', 30, 60, false]
])('a low stage: %s', (_, width, height, low) => { expect(isLow(width, height)).toBe(low); });
