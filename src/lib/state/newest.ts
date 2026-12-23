/**
 * Asks questions whose answers can overtake each other, and only takes the answer to the last one asked. Awaiting an
 * overtaken question waits for that last answer instead, so whoever asked reads what is true now.
 *
 *     #load = newest(backend.listAccounts, (list) => { this.list = list; });
 */
export function newest<T>(ask: () => Promise<T>, take: (answer: T) => void): () => Promise<void> {
  let last: Promise<void> | null = null;
  return () => {
    const mine: Promise<void> = ask().then(
      (answer) => { if (mine === last) take(answer); else return last!; },
      (problem) => { if (mine === last) throw problem; return last!; }
    );
    return (last = mine);
  };
}
