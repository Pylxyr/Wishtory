import type { Environment } from 'vitest/runtime';

/**
 * Tests run in plain Node, which is quick, but with the stores compiled the way a page gets them: Vitest's own "node"
 * would compile them for a server, where effects never run. The one browser feature they need is stood in for here.
 */
export default {
  name: 'stores',
  viteEnvironment: 'client',
  setup() {
    const memory = new Map<string, string>();
    const localStorage = {
      getItem: (key: string) => memory.get(key) ?? null,
      setItem: (key: string, value: string) => void memory.set(key, value)
    };
    Object.defineProperty(globalThis, 'localStorage', { value: localStorage, configurable: true });
    return { teardown() {} };
  }
} satisfies Environment;
