import { describe, expect, it } from 'vitest';
import { GameStatus } from '@/types/enums';
import { GAME_STATUS_LABELS, gameStatusLabel, seatsLabel } from '../gameStatusLabels';

describe('game status labels', () => {
  it('labels every status in plain English', () => {
    for (const status of Object.values(GameStatus)) {
      expect(GAME_STATUS_LABELS[status]).not.toMatch(/_/);
    }
  });

  it('falls back to the raw value for an unknown status', () => {
    expect(gameStatusLabel('SOMETHING_NEW')).toBe('SOMETHING_NEW');
  });

  it('shows seats taken out of two', () => {
    expect(seatsLabel(1)).toBe('1 of 2 players');
  });
});
