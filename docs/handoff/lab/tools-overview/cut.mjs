// node cut.mjs out x,y,w,h scale files   the same part of many pictures under each other
import { launch } from './lib.mjs'; import { readFileSync } from 'node:fs';
const [out, box, scale, ...files] = process.argv.slice(2), [x, y, w, h] = box.split(',').map(Number), s = +scale;
const b = await launch(), p = await b.newPage({ viewport: { width: Math.ceil(w * s), height: 400 } });
await p.setContent(`<body style="margin:0;background:#888">${files.map((f) => `<div style="overflow:hidden;width:${w * s}px;height:${h * s}px;margin-bottom:6px"><img style="transform-origin:0 0;transform:scale(${s}) translate(-${x}px,-${y}px)" src="data:image/png;base64,${readFileSync(f).toString('base64')}"></div>`).join('')}`);
await p.screenshot({ path: out, fullPage: true }); await b.close();
