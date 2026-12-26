import { launch, open } from './lib.mjs';
const b = await launch(); const t = Date.now();
const { page, errors } = await open(b, { width: 1280, height: 720, query: process.argv[2] ?? '' }).catch((e) => ({ errors: [String(e)] })); console.log(Date.now() - t, 'ms', errors, page ? await page.locator('#page h2').allTextContents() : ''); await b.close();
