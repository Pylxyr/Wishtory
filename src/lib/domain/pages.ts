/** The pages that show the game on screen, in the order of their tabs. */
export const GAME_PAGES = ['overview', 'history', 'insights', 'collection'] as const;
/** The pages about Wishtory itself, in the order of their tabs. */
export const APP_PAGES = ['transfer', 'accounts', 'settings', 'about'] as const;

export type GamePage = (typeof GAME_PAGES)[number];
export type AppPage = (typeof APP_PAGES)[number];
export type PageId = GamePage | AppPage;

export const PAGE_LABEL: Readonly<Record<PageId, string>> = {
  overview: 'Overview', history: 'History', insights: 'Insights', collection: 'Collection',
  transfer: 'Import and export', accounts: 'Accounts', settings: 'Settings', about: 'About'
};

const ORDER: readonly PageId[] = [...GAME_PAGES, ...APP_PAGES];
export const isPage = (value: unknown): value is PageId => ORDER.includes(value as PageId);
export const isGamePage = (page: PageId): page is GamePage => (GAME_PAGES as readonly PageId[]).includes(page);
/** Whether `to` comes after `from` in the order of the tabs, which decides the side a page enters from. */
export const isForward = (from: PageId, to: PageId): boolean => ORDER.indexOf(to) >= ORDER.indexOf(from);
