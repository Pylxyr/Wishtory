// One request to an upstream source, with a time limit and three tries: a dropped connection, a time-out,
// a 429 or a 5xx is tried again, so one bad moment does not fail the daily run. Other statuses are answers.
import { setTimeout as sleep } from 'node:timers/promises';

/** `{ response, body }`; `body` is what `read` returns for a successful response, else null. */
export async function fetchRetry(url, init = {}, { fetchImpl = fetch, read = (r) => r, tries = 3, timeoutMs = 30_000, delayMs = 2_000 } = {}) {
  for (let attempt = 1; ; attempt++) {
    try {
      // The signal also covers reading the body, so a stalled download ends too.
      const response = await fetchImpl(url, { ...init, signal: AbortSignal.timeout(timeoutMs) });
      if ((response.status === 429 || response.status >= 500) && attempt < tries) throw new Error(`status ${response.status}`);
      return { response, body: response.ok ? await read(response) : null };
    } catch (error) {
      if (attempt >= tries) throw new Error(`Request failed after ${tries} tries (${error.message}): ${url}`);
      await sleep(delayMs * attempt);
    }
  }
}
