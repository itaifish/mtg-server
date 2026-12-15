import { GameStatus } from '@/types/enums';

export const GAME_STATUS_LABELS = {
  [GameStatus.WAITING_FOR_PLAYERS]: 'Waiting for an opponent',
  [GameStatus.CHOOSING_PLAY_ORDER]: 'Choosing who goes first',
  [GameStatus.MULLIGAN]: 'Mulligans',
  [GameStatus.IN_PROGRESS]: 'In progress',
  [GameStatus.FINISHED]: 'Finished',
} as const satisfies Record<GameStatus, string>;

export const SEATS_PER_GAME = 2;

export function gameStatusLabel(status: string): string {
  return GAME_STATUS_LABELS[status as GameStatus] ?? status;
}

export function seatsLabel(playerCount: number): string {
  return `${playerCount} of ${SEATS_PER_GAME} players`;
}
