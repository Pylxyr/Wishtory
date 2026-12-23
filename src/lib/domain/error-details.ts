/**
 * An error as text for a report. Web addresses are left out, because a history link carries a login key, and so are
 * account numbers.
 */
export function errorDetails(problem: unknown, about: { version: string; page: string; game: string }): string {
  const { code, name, message } = (problem ?? {}) as { code?: string; name?: string; message?: string };
  const text = (message ?? String(problem)).replace(/\b[a-z][a-z+.-]*:\/\/\S+/gi, '(address left out)').replace(/\bauthkey\S*/gi, '(key left out)').replace(/\b\d{8,10}\b/g, '(account left out)');
  return `Wishtory ${about.version}\nPage: ${about.page}, ${about.game}\nError: ${code ?? name ?? 'unknown'}\n${text}`;
}
