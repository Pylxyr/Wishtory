import { expect, test } from 'vitest';
import shell from '../../../src-tauri/src/commands.rs?raw';
import main from '../../../src-tauri/src/main.rs?raw';
import client from './client.ts?raw';
import contract from './commands.ts?raw';
import { handlers } from './mock';

/** A command as a line of `commands.ts` writes it: the type of each argument, and of the answer. */
type Signature = { args: Record<string, string>; result: string };
type Signatures = Record<string, Signature>;

const names = (text: string, pattern: RegExp) => [...text.matchAll(pattern)].map(([, name]) => name).sort();

// ---- commands.ts ----

const plain = (type: string) => type.replaceAll('T.', '').trim();
/** Several numbers in place of any: the interface may promise more than the Rust side asks for. */
const argument = (type: string) => (/^\d+( \| \d+)*$/.test(type) ? 'number' : type);

function ofInterface(): Signatures {
  const both = /^type Of = (\{.*\});$/m.exec(contract)![1];
  return Object.fromEntries([...contract.matchAll(/^ {2}(\w+): \{ args: (.*); result: (.*) \};$/gm)].map(([, name, args, result]) => {
    const fields = plain(args.replace(/\bOf\b/, both)).matchAll(/(\w+): ([^;}]+?)(?=;| \})/g);
    return [name, { args: Object.fromEntries([...fields].map(([, field, type]) => [field, argument(type)])), result: plain(result) }];
  }));
}

// ---- src-tauri ----

const RENAMED: Record<string, string> = { Game: 'GameId', Pool: 'PoolKey', About: 'AboutInfo', String: 'string', '&str': 'string', bool: 'boolean', '()': 'void', 'Channel<RefreshEvent>': 'RefreshChannel', 'Channel<ImportProgress>': 'ImportChannel' };
/** What Tauri hands over by itself. */
const INSIDE = /^(State<|AppHandle$|WebviewWindow$)/;

function inTypeScript(rust: string): string {
  const [, outer, inner] = /^(Option|Vec)<(.*)>$/.exec(rust) ?? [];
  if (outer === 'Option') return `${inTypeScript(inner)} | null`;
  if (outer === 'Vec') return `${inTypeScript(inner)}[]`;
  return /^[iu](\d+|size)$/.test(rust) ? 'number' : RENAMED[rust] ?? rust;
}
const camel = (name: string) => name.replace(/_(\w)/g, (_, letter: string) => letter.toUpperCase());

function ofShell(): Signatures {
  const commands = shell.matchAll(/^#\[tauri::command(?:\(async\))?\]\npub (?:async )?fn (\w+)\(([^)]*)\)(?: -> (.+))? \{$/gm);
  return Object.fromEntries([...commands].map(([, name, parameters, answer = '()']) => {
    const args = [...parameters.matchAll(/(\w+): ((?:<[^>]*>|[^,<])+)/g)].filter(([, , type]) => !INSIDE.test(type));
    return [name, { args: Object.fromEntries(args.map(([, field, type]) => [camel(field), inTypeScript(type.trim())])), result: inTypeScript(/^Reply<(.*)>$/.exec(answer)?.[1] ?? answer) }];
  }));
}

test('every command has both ends, with the same arguments and the same answer', () => {
  const [ours, theirs] = [ofInterface(), ofShell()];
  expect(ours).toEqual(theirs);
  const all = Object.keys(theirs).sort();
  expect(shell.split('\n#[tauri::command').length - 1, 'every command of the shell was read').toBe(all.length);
  expect(names(main, /commands::(\w+),$/gm), 'handed to Tauri').toEqual(all);
  expect(Object.keys(handlers).sort(), 'answered by the mock').toEqual(all);
  expect(names(client, /\bcall\('(\w+)'/g), 'called by the client').toEqual(all);
});
