// Text from elsewhere (names from upstream data, notes) that ends up in Markdown on GitHub: a pull request,
// an issue or a run summary. It must not notify anyone, link anywhere or carry markup. The same rules as
// `plain` in release_notes.py, which does this for commit subjects and release notes, except that the notes keep
// this repository's own "#12", a useful link there.
const MAX = 300;

export function plain(text) {
  let out = String(text ?? '')
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, '$1') // images
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1') // links
    .replace(/\[([^\]]+)\]\[[^\]]*\]/g, '$1') // reference links
    .replace(/<\/?[A-Za-z!][^>]*>|<https?:\/\/[^>]*>/g, '') // HTML and autolinks
    .replace(/(?:https?|ftp):\/\/\S+|(?<![A-Za-z0-9])www\.\S+/gi, '') // "_" and "*" do not stop GitHub linking
    // "&#64;" would be a mention once rendered. Before "&lt;" is written, and not again on text already done.
    .replace(/&(?!(?:amp|lt);)/g, '&amp;')
    .replace(/</g, '&lt;') // whatever is left cannot open a tag
    .replace(/\]([(:[])/g, '] $1') // nor a link the patterns above missed
    .replace(/@(?=[A-Za-z0-9])/g, '@\u200b')
    // "Fixes #12" or "owner/repo#1" in a pull request would close an issue.
    .replace(/#(?=\d)/g, '#\u200b')
    .replace(/(?<![A-Za-z0-9])(GH-)(?=\d)/gi, '$1\u200b') // "_GH-7_" counts too
    .split(/\s+/)
    .filter(Boolean)
    .join(' ');
  if (out.length > MAX) out = `${out.slice(0, MAX - 1).trimEnd()}…`;
  return out;
}
