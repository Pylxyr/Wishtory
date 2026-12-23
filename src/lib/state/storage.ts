// The web view's own storage, which can be missing, full or hold something unreadable. Losing it must never stop the
// app: a choice then simply lasts until the window closes.

export function readStored(key: string): string | null {
  try { return localStorage.getItem(key); } catch { return null; }
}

export function writeStored(key: string, value: string): void {
  try { localStorage.setItem(key, value); } catch { /* see above */ }
}
