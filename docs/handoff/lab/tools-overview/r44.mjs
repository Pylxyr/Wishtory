import { readFileSync, writeFileSync } from 'node:fs';
for (const f of ['e2e/out/mutate.mjs', 'e2e/out/compose.mjs']) {
  let m = readFileSync(f, 'utf8');
  // What is taken out is noted in e2e/out/taken-out.json first; the next start puts it back if this one was stopped.
  m = m.replace("import { readFileSync, writeFileSync } from 'node:fs';", "import { existsSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs';\nconst NOTE = 'e2e/out/taken-out.json';\nif (existsSync(NOTE)) { const { file, was } = JSON.parse(readFileSync(NOTE, 'utf8')); writeFileSync(file, was); unlinkSync(NOTE); console.log('put back', file); }\nif (process.argv[2] === 'restore') process.exit();");
  m = m.replace(/writeFileSync\(file, was\.replace/g, 'writeFileSync(NOTE, JSON.stringify({ file, was })); writeFileSync(file, was.replace').replace(/finally \{ writeFileSync\(file, was\);/g, 'finally { writeFileSync(file, was); unlinkSync(NOTE);');
  writeFileSync(f, m);
}
