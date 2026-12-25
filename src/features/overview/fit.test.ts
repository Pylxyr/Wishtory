import { expect, test } from 'vitest';
import { linesOf, setNames } from './fit';

test('a name is broken into lines as even as its words allow', () => {
  expect(linesOf('Long May Rainbows Adorn the Sky', 2)).toEqual(['Long May Rainbows', 'Adorn the Sky']);
  expect(linesOf('Dan Heng • Imbibitor Lunae', 2)).toEqual(['Dan Heng\u00a0•', 'Imbibitor Lunae']);
  expect(linesOf('Dan Heng • Imbibitor Lunae', 1)).toEqual(['Dan Heng\u00a0• Imbibitor Lunae']);
  expect(linesOf('Ninjutsu Inscription: Dazzling Evilbreaker', 3)).toEqual(['Ninjutsu', 'Inscription:', 'Dazzling Evilbreaker']);
  expect(linesOf('Acheron', 3)).toEqual(['Acheron']);
  expect(linesOf('', 2)).toEqual(['']);
});

test('all names of a stage have one size, and lines only where no size takes them on one', () => {
  const four = ['Aeon ★ Aha', 'Acheron', 'Dan Heng • Imbibitor Lunae', 'Jing Yuan'], places = (room: number) => four.map((name) => ({ name, room }));
  expect(setNames('star_rail', places(30), 'h2')).toMatchObject({ size: 'h2', lines: [['Aeon ★ Aha'], ['Acheron'], ['Dan Heng\u00a0• Imbibitor Lunae'], ['Jing Yuan']] });
  expect(setNames('star_rail', places(19.4), 'h2').size).toBe('h3'); // smaller, but still on one line
  const two = setNames('star_rail', places(14), 'h2');
  expect(two.size).toBe('h2');
  expect(two.lines).toEqual([['Aeon ★ Aha'], ['Acheron'], ['Dan Heng\u00a0•', 'Imbibitor Lunae'], ['Jing Yuan']]); // only what has to
  expect(setNames('star_rail', places(14), 'body').size).toBe('body'); // no more than there is height for
  expect(setNames('star_rail', places(4), 'h2')).toMatchObject({ size: 'small' });
  // One narrow place decides for all of them, and a place that is not measured yet for none.
  expect(setNames('genshin', [{ name: 'Skirk', room: 30 }, { name: 'Torrents of Spring', room: 11 }], 'h2').size).toBe('body');
  expect(setNames('genshin', [{ name: 'Torrents of Spring', room: Infinity }], 'h2')).toMatchObject({ size: 'h2', lines: [['Torrents of Spring']] });
});
