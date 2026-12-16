import type { PlayerInfo } from '@/types/models';

type SeatedPlayer = Pick<PlayerInfo, 'playerId' | 'handSize' | 'librarySize'>;

export interface BoardSeats {
  /** The player whose permanents lie on the near half of the table. */
  nearPlayerId: string;
  /** Face-down cards to draw for the near player's hand. 0 when the viewer sees that hand face up. */
  nearHiddenHandSize: number;
  nearLibrarySize: number;
  farHandSize: number;
  farLibrarySize: number;
}

/**
 * Who sits on which side of the table. A seated player sits on the near side.
 * A viewer with no seat sees the table from the seat of the first player, so
 * each player's permanents still lie on that player's half.
 */
export function boardSeats(players: readonly SeatedPlayer[], viewerId: string | null): BoardSeats {
  const seated = viewerId !== null && players.some((player) => player.playerId === viewerId);
  const near = seated ? players.find((player) => player.playerId === viewerId) : players[0];
  const far = players.find((player) => player.playerId !== near?.playerId);
  return {
    nearPlayerId: near?.playerId ?? viewerId ?? '',
    nearHiddenHandSize: seated ? 0 : near?.handSize ?? 0,
    nearLibrarySize: near?.librarySize ?? 0,
    farHandSize: far?.handSize ?? 0,
    farLibrarySize: far?.librarySize ?? 0,
  };
}
