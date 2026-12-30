import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { refresh, session, startup } from '../lib/state';
import { onShortcut } from './shortcuts';

vi.mock('../lib/state/rem', () => ({ rem: { px: 16 } })); // the only store that needs a window to look at

const openGame = vi.spyOn(session, 'openGame').mockResolvedValue();
const openPage = vi.spyOn(session, 'openPage').mockResolvedValue();
const start = vi.spyOn(refresh, 'start').mockResolvedValue();
const reload = vi.fn();
let dialog = false;

/** A key as the browser reports it: what it writes, and where it is on the keyboard. Answers whether Wishtory took it. */
const press = (key: string, code: string, held: Partial<KeyboardEvent> = { ctrlKey: true }): boolean => {
  const preventDefault = vi.fn();
  onShortcut({ key, code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, repeat: false, preventDefault, ...held } as unknown as KeyboardEvent);
  return preventDefault.mock.calls.length > 0;
};

beforeEach(() => {
  vi.clearAllMocks();
  startup.phase = 'ready';
  dialog = false;
  vi.stubGlobal('document', { querySelector: () => (dialog ? {} : null), getElementById: () => null }); // there is no page
  vi.stubGlobal('location', { reload });
});
afterEach(() => vi.unstubAllGlobals());

describe('the keys that work everywhere', () => {
  it.each([
    ['English', '2', 'Digit2'], ['French', 'é', 'Digit2'], ['Czech', 'ě', 'Digit2'], ['the number block', '2', 'Numpad2']
  ])('open a game on a keyboard: %s', (_, key, code) => {
    expect(press(key, code)).toBe(true);
    expect(openGame).toHaveBeenCalledExactlyOnceWith('star_rail');
  });

  it('leave Alt with the number block alone, which Windows types characters with', () => {
    press('1', 'Numpad1', { altKey: true });
    expect(openGame).not.toHaveBeenCalled();
    press('1', 'Digit1', { altKey: true });
    expect(openGame).toHaveBeenCalledExactlyOnceWith('genshin');
  });

  it('go by the letter that is written on the key, and by its place where the letters are not Latin', () => {
    press('r', 'KeyR'); press('к', 'KeyR'); press('R', 'KeyR'); // the last with Caps Lock
    expect(start).toHaveBeenCalledTimes(3);
    press(',', 'KeyM'); press('б', 'Comma'); // French, Russian
    expect(openPage.mock.calls).toEqual([['settings'], ['settings']]);
    expect(press(';', 'Comma'), 'French: that key is not a comma').toBe(false);
    expect(press('p', 'KeyR'), 'Dvorak: P is where R is elsewhere').toBe(false);
    expect(start).toHaveBeenCalledTimes(3);
  });

  it('search the page that is open where it has a search of its own, and History from everywhere else', () => {
    const page = vi.spyOn(session, 'page', 'get');
    for (const open of ['overview', 'collection'] as const) { page.mockReturnValue(open); press('f', 'KeyF'); }
    page.mockRestore();
    expect(openPage.mock.calls).toEqual([['history'], ['collection']]);
  });

  it('leave other keys to the field or page that has them', () => {
    expect(press('r', 'KeyR', {})).toBe(false);
    expect(press('r', 'KeyR', { ctrlKey: true, shiftKey: true })).toBe(false);
    expect(press('2', 'Digit2', { ctrlKey: true, altKey: true }), 'AltGr').toBe(false);
    expect(press('4', 'Digit4')).toBe(false);
  });

  it('do nothing under a dialog or while a key is held, and never reload the page', () => {
    dialog = true;
    expect(press('r', 'KeyR')).toBe(true);
    dialog = false;
    expect(press('r', 'KeyR', { ctrlKey: true, repeat: true })).toBe(true);
    expect(start).not.toHaveBeenCalled();
  });

  it('try again after a failed start, where there is nothing else to do', () => {
    startup.phase = 'failed';
    for (const [key, code] of [['2', 'Digit2'], ['f', 'KeyF'], [',', 'Comma']]) expect(press(key, code)).toBe(true);
    expect([openGame, openPage, reload].every((f) => f.mock.calls.length === 0)).toBe(true);
    press('r', 'KeyR');
    expect(start).not.toHaveBeenCalled();
    expect(reload).toHaveBeenCalledOnce();
  });
});
