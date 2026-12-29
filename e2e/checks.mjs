// What runs the checks of shell.mjs and overview.mjs: each check in a browser of its own, as many side by side as this PC
// takes. Words after `--` run only the checks whose name has them, E2E_URL uses a server that is already running, and
// E2E_SLOTS=4 leaves more of the PC to others.
import assert from 'node:assert/strict';
import { availableParallelism } from 'node:os';
import { atEverySize, openBrowser, sleep, startApp } from './harness.mjs';

export const app = await startApp();
let failed = 0, ran = 0;

const queue = [];
/** Puts a check in line. Each opens a browser of its own, so they run side by side; `slots` is how much of the PC one takes. */
export const later = (name, slots, run) => queue.push({ name, slots, run });

/** A check in a window of its own. */
export const check = (name, { query = '', mock, ...options }, run) => later(name, 1, async (shot) => {
  const { browser, page, errors } = await openBrowser({ init: mock, ...options });
  try {
    await page.goto(`${app.url}/${query}`);
    await page.locator('#page h2').first().waitFor();
    await run(page);
    assert.deepEqual(errors, []);
  } catch (e) {
    await page.screenshot({ path: shot }).catch(() => {});
    throw e;
  } finally { await browser.close(); }
});

/** A check that goes through every size by itself, in as many windows, and returns a list of what is wrong. */
export const checkSizes = (name, options) => later(name, 3, async () => {
  const wrong = await atEverySize(app.url, options);
  if (wrong.length) throw new Error(wrong.join('\n'));
});

/** Runs what is in line, the large ones first so that none is left over at the end. */
async function runAll(only) {
  const waiting = queue.filter(({ name }) => name.includes(only)).sort((a, b) => b.slots - a.slots);
  if (!waiting.length) { failed++; console.log(`FAIL no check has "${only}" in its name`); }
  const running = new Set();
  let free = Math.max(3, Number(process.env.E2E_SLOTS) || Math.min(8, availableParallelism() >> 1));
  while (waiting.length || running.size) {
    const next = waiting.findIndex(({ slots }) => slots <= free);
    if (next < 0) { await Promise.race(running); continue; }
    const [{ name, slots, run }] = waiting.splice(next, 1);
    free -= slots;
    const done = run(`e2e/out/failed-${queue.findIndex((q) => q.name === name) + 1}.png`).then(
      () => { ran++; console.log(`ok   ${name}`); },
      (e) => { failed++; console.log(`FAIL ${name}\n     ${String(e.message).split('\n').slice(0, 20).join('\n     ')}`); }
    ).then(() => { free += slots; running.delete(done); });
    running.add(done);
  }
}

/** Waits for what `read` gives to become `value`; on a busy PC that can take a while. */
export async function becomes(read, value) {
  const until = Date.now() + 10_000;
  let last;
  do {
    last = await read();
    if (JSON.stringify(last) === JSON.stringify(value)) return;
    await sleep(25);
  } while (Date.now() < until);
  assert.deepEqual(last, value);
}

/** Runs every check that was put in line, or those named on the command line, and ends with whether all passed. */
export async function finish() {
  await runAll(process.argv.slice(2).join(' '));
  app.stop();
  console.log(failed ? `${failed} failed` : `all passed: ${ran}`);
  process.exit(failed ? 1 : 0);
}
