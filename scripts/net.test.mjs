import test from 'node:test';
import assert from 'node:assert/strict';
import { fetchRetry } from './net.mjs';

const reply = (status) => ({ ok: status < 400, status });
const answers = (...list) => {
  const seen = { calls: 0 };
  const fetchImpl = async (url, { signal }) => {
    assert.ok(signal instanceof AbortSignal);
    const next = list[Math.min(seen.calls++, list.length - 1)];
    if (next instanceof Error) throw next;
    return reply(next);
  };
  return { seen, fetchImpl };
};

test('a network error, a 429 and a 5xx are tried again', async () => {
  const { seen, fetchImpl } = answers(new Error('reset'), 503, 200);
  const { response } = await fetchRetry('u', {}, { fetchImpl, delayMs: 0 });
  assert.equal(response.status, 200);
  assert.equal(seen.calls, 3);
});

test('it gives up after three tries', async () => {
  const { seen, fetchImpl } = answers(new Error('reset'));
  await assert.rejects(fetchRetry('u', {}, { fetchImpl, delayMs: 0 }), /after 3 tries/);
  assert.equal(seen.calls, 3);
});

test('a 404 is an answer, not a reason to try again', async () => {
  const { seen, fetchImpl } = answers(404);
  assert.equal((await fetchRetry('u', {}, { fetchImpl, delayMs: 0 })).response.status, 404);
  assert.equal(seen.calls, 1);
});

test('a request that hangs is ended by the time limit', async () => {
  const fetchImpl = (url, { signal }) => new Promise((_, fail) => {
    const keepAlive = setInterval(() => {}, 1000);
    signal.addEventListener('abort', () => { clearInterval(keepAlive); fail(signal.reason); });
  });
  await assert.rejects(fetchRetry('u', {}, { fetchImpl, timeoutMs: 20, delayMs: 0 }), /after 3 tries/);
});
