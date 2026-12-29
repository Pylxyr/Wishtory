import { rankLabel } from '../../lib/domain/games';
import { catalog, session } from '../../lib/state';

/** The name of a featured item. A banner can come before the catalog knows who it brings: then it is somebody new. */
export const nameOf = (id: string, rank: 5 | 4 = 5): string => catalog.itemById(id)?.name ?? `New ${rankLabel(session.game, rank)}`;
