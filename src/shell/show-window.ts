import { backend } from '../lib/backend/client';
import { theme } from '../lib/state';

let asked = false;
/**
 * Rust keeps the window hidden until this, so that it never opens as an empty rectangle. Call it when the page has
 * something to show; only the first call counts. It leaves the browser a moment to draw but does not wait for a frame:
 * WebKitGTK draws none as long as the window is hidden, and gives it a width and height of 0. The window is filled with
 * the page's own colour until the first frame, so a light page does not open with a dark flash.
 */
export function showWindow(): void {
  if (asked) return;
  asked = true;
  setTimeout(() => backend.windowReady(theme.colours.bg).catch(() => {}), 50); // without it Rust shows the window by itself, a little later
}
