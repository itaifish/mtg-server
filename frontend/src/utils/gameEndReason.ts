import type { GameClockInfo } from '@/types/api';
import type { PlayerInfo } from '@/types/models';

/** CR 104.3d: a player with ten or more poison counters loses the game. */
const POISON_LOSS_COUNT = 10;

type EndedPlayer = Pick<PlayerInfo, 'playerId' | 'name' | 'lifeTotal' | 'poisonCounters' | 'hasLost'>;

interface LossCause {
  applies: (player: EndedPlayer, clock: GameClockInfo | undefined) => boolean;
  sentence: (name: string) => string;
}

/** The causes the game state proves, in the order they are checked. */
const LOSS_CAUSES: readonly LossCause[] = [
  {
    applies: (player, clock) => clock?.timedOutPlayerId === player.playerId,
    sentence: (name) => `${name} ran out of time.`,
  },
  {
    applies: (player) => player.lifeTotal <= 0,
    sentence: (name) => `${name}'s life total reached 0.`,
  },
  {
    applies: (player) => player.poisonCounters >= POISON_LOSS_COUNT,
    sentence: (name) => `${name} has ${POISON_LOSS_COUNT} or more poison counters.`,
  },
];

/**
 * Why the game ended, when the state shows it: a clock at zero, a life total
 * at zero, or ten or more poison counters. Null for a concession or any other
 * cause the state does not record, and when more than one player lost.
 */
export function gameEndReason(players: readonly EndedPlayer[], clock?: GameClockInfo): string | null {
  const losers = players.filter((player) => player.hasLost === true
    || player.lifeTotal <= 0
    || clock?.timedOutPlayerId === player.playerId);
  if (losers.length !== 1) return null;
  const [loser] = losers;
  const cause = LOSS_CAUSES.find((candidate) => candidate.applies(loser, clock));
  return cause ? cause.sentence(loser.name) : null;
}
