import { describe, expect, it } from 'vitest';
import { GameFormat, GameStatus } from '@/types/enums';
import type { GameSummary } from '@/stores/lobbyStore';
import {
  ALL_FORMATS,
  FORMAT_FILTER_OPTIONS,
  SORT_OPTIONS,
  formatLabel,
  isFormatFilter,
  isGameSort,
  viewGames,
} from '../gameListView';

function game(gameId: string, name: string, format: GameFormat, playerCount: number): GameSummary {
  return { gameId, name, format, playerCount, status: GameStatus.WAITING_FOR_PLAYERS };
}

const GAMES = [
  game('g1', 'Zeta', GameFormat.MODERN, 2),
  game('g2', 'Alpha', GameFormat.PAUPER, 1),
  game('g3', 'Mid', GameFormat.MODERN, 1),
];

const ids = (games: GameSummary[]) => games.map((g) => g.gameId);

describe('viewGames', () => {
  it('keeps the server order for newest first', () => {
    expect(ids(viewGames(GAMES, { format: ALL_FORMATS, sort: 'newest' }))).toEqual(['g1', 'g2', 'g3']);
  });

  it('sorts by name', () => {
    expect(ids(viewGames(GAMES, { format: ALL_FORMATS, sort: 'name' }))).toEqual(['g2', 'g3', 'g1']);
  });

  it('sorts by format, then by name', () => {
    expect(ids(viewGames(GAMES, { format: ALL_FORMATS, sort: 'format' }))).toEqual(['g3', 'g1', 'g2']);
  });

  it('puts the games with the most open seats first', () => {
    expect(ids(viewGames(GAMES, { format: ALL_FORMATS, sort: 'openSeats' }))).toEqual(['g2', 'g3', 'g1']);
  });

  it('shows only the chosen format', () => {
    expect(ids(viewGames(GAMES, { format: GameFormat.MODERN, sort: 'newest' }))).toEqual(['g1', 'g3']);
  });

  it('leaves the input list alone', () => {
    const input = [...GAMES];
    viewGames(input, { format: ALL_FORMATS, sort: 'name' });
    expect(ids(input)).toEqual(['g1', 'g2', 'g3']);
  });
});

describe('list options', () => {
  it('offers every format plus all formats', () => {
    expect(FORMAT_FILTER_OPTIONS.map((o) => o.value)).toEqual([ALL_FORMATS, ...Object.values(GameFormat)]);
  });

  it('accepts only known sort and format values', () => {
    for (const option of SORT_OPTIONS) expect(isGameSort(option.value)).toBe(true);
    expect(isGameSort('toString')).toBe(false);
    expect(isFormatFilter(GameFormat.PAUPER)).toBe(true);
    expect(isFormatFilter(ALL_FORMATS)).toBe(true);
    expect(isFormatFilter('CUBE')).toBe(false);
  });

  it('labels a format the client does not know by its value', () => {
    expect(formatLabel(GameFormat.MODERN)).toBe('Modern');
    expect(formatLabel('CUBE')).toBe('CUBE');
  });
});
