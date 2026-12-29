import { expect, test } from 'vitest';

test('page sources never treat text as HTML', () => {
  const sources = import.meta.glob<string>([
    '/index.html', '/src/**/*.{svelte,html,js,mjs,ts,jsx,tsx}', '!/src/**/*.test.*'
  ], { query: '?raw', import: 'default', eager: true });
  const markup = /\{\s*@html\b|\b(?:innerHTML|outerHTML|insertAdjacentHTML|setHTML(?:Unsafe)?|parseHTML(?:Unsafe)?|createContextualFragment|srcdoc|dangerouslySetInnerHTML)\b|\bdocument\s*\.\s*write(?:ln)?\b/i;
  for (const [path, source] of Object.entries(sources)) expect(source, path).not.toMatch(markup);
});
