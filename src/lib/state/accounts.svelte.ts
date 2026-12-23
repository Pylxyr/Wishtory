import { backend } from '../backend/client';
import type { Account } from '../backend/types.gen';
import { newest } from './newest';

/**
 * The saved accounts of every game. In its own file so that `session` (which account is open) and `library` (what is
 * saved about it) can both use the list without needing each other. Pages read `library.accounts`.
 */
class Accounts {
  list = $state.raw<readonly Account[]>([]);
  load = newest(backend.listAccounts, (list) => { this.list = list; });
}
export const accounts = new Accounts();
