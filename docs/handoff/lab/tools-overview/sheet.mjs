// node sheet.mjs out.png rowHeight file file ...   lays pictures in rows, each as high as rowHeight
import { launch } from './lib.mjs';
import { readFileSync } from 'node:fs';
const [out, h, ...files] = process.argv.slice(2);
const b = await launch(), p = await b.newPage({ viewport: { width: 1900, height: 800 } });
await p.setContent(`<body style="margin:0;background:#888;display:flex;flex-wrap:wrap;gap:6px;font:12px sans-serif">${files.map((f) => `<div><img style="height:${h}px;display:block" src="data:image/png;base64,${readFileSync(f).toString('base64')}">${f.split(/[\\/]/).pop()}</div>`).join('')}`);
await p.screenshot({ path: out, fullPage: true });
await b.close();
