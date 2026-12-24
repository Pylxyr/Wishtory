import type { GameId, PullPlan } from '../backend/types.gen';
import { INFO } from './games';

/** What the chance in a plan counts on, as sentences for whoever asks how sure it is. */
export function planNotes(game: GameId, plan: Omit<PullPlan, 'cdf'>): string[] {
  const star = INFO[game].r5, notes: string[] = [];
  if (plan.incomplete) notes.push('Some of your pulls here are missing, so this starts from 0 and counts on no guarantee. It may take fewer pulls.');
  else if (plan.at_least) notes.push('Pulls you made before the saved ones count too, so it may take fewer.');
  if (plan.featured && plan.guaranteed === null && !plan.incomplete) notes.push(`It is not known whether your next ${star} is guaranteed, so this does not count on it.`);
  if (!plan.featured) notes.push(plan.pool === 'chronicled' ? `Any ${star} counts here, because the game does not say which one you charted a course for.` : `Any ${star} counts here, because none is featured.`);
  if (game === 'genshin' && plan.pool === 'weapon') notes.push(`It is for one weapon, chosen on the Epitomized Path, with no Fate Point yet. With a Fate Point your next ${star} is certain to be that weapon.`);
  if (game === 'genshin' && plan.pool === 'character' && plan.guaranteed !== true) notes.push('Every chance at the featured character is counted as 55%. Capturing Radiance may raise it, but the game does not say by how much.');
  return notes;
}
