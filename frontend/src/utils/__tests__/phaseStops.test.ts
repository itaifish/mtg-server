import { beforeEach, describe, expect, it } from 'vitest';
import { GamePhase } from '@/types/enums';
import { loadPhaseStops, nextStopPhase, PHASE_ORDER, savePhaseStops } from '../phaseStops';

describe('phase stops', () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it('lists every phase in turn order', () => {
    expect(PHASE_ORDER).toHaveLength(13);
    expect(PHASE_ORDER[0]).toBe(GamePhase.UNTAP);
    expect(PHASE_ORDER[PHASE_ORDER.length - 1]).toBe(GamePhase.CLEANUP);
  });

  it('has no next stop when no phase is set', () => {
    expect(nextStopPhase(GamePhase.UPKEEP, [])).toBeNull();
  });

  it('finds the next stop after the current phase', () => {
    expect(nextStopPhase(GamePhase.PRECOMBAT_MAIN, [GamePhase.END_STEP])).toBe(GamePhase.END_STEP);
  });

  it('wraps into the next turn', () => {
    expect(nextStopPhase(GamePhase.END_STEP, [GamePhase.UPKEEP])).toBe(GamePhase.UPKEEP);
  });

  it('finds the single stop even when it is the current phase', () => {
    expect(nextStopPhase(GamePhase.UPKEEP, [GamePhase.UPKEEP])).toBe(GamePhase.UPKEEP);
  });

  it('saves and loads the stops in turn order', () => {
    savePhaseStops([GamePhase.END_STEP, GamePhase.UPKEEP]);

    expect(loadPhaseStops()).toEqual([GamePhase.UPKEEP, GamePhase.END_STEP]);
  });

  it('ignores a saved value that is not a list of phases', () => {
    localStorage.setItem('mtg-phase-stops', JSON.stringify({ phase: GamePhase.UPKEEP }));

    expect(loadPhaseStops()).toEqual([]);
  });
});
