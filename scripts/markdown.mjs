// Text from elsewhere (names from upstream data, notes) that ends up in Markdown on GitHub: a pull request,
// an issue or a run summary. It must not notify anyone, link anywhere or carry markup. The same rules as
// `plain` in release_notes.py, which does this for commit subjects and release notes.
const MAX = 300;

export function plain(text) {
  let out = String(text ?? '')
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, '$1') // images
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1') // links
    .replace(/\[([^\]]+)\]\[[^\]]*\]/g, '$1') // reference links
    .replace(/<\/?[A-Za-z!][^>]*>|<https?:\/\/[^>]*>/g, '') // HTML and autolinks
    .replace(/(?:https?|ftp):\/\/\S+|\bwww\.\S+/gi, '')
    .replace(/</g, '&lt;') // whatever is left cannot open a tag
    .replace(/\]([(:[])/g, '] $1') // nor a link the patterns above missed
    .replace(/@(?=[A-Za-z0-9])/g, '@\u200b')
    .split(/\s+/)
    .filter(Boolean)
    .join(' ');
  if (out.length > MAX) out = `${out.slice(0, MAX - 1).trimEnd()}…`;
  return out;
}
