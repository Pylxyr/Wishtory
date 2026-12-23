import { backend } from '../lib/backend/client';

let asked = false;
/**
 * Rust keeps the window hidden until this, so that it never opens as an empty rectangle. Call it when the page has
 * something to show; only the first call counts. It leaves the browser a moment to draw but does not wait for a frame:
 * WebKitGTK draws none as long as the window is hidden.
 */
export function showWindow(): void {
  if (asked) return;
  asked = true;
  setTimeout(() => backend.windowReady().catch(() => {}), 50); // without it Rust shows the window by itself, a little later
}
