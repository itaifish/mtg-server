import { GamePhase } from '@/types/enums';

/** The short name of each step and phase on the phase bar and in the phase stop settings. */
export const PHASE_LABELS = {
  [GamePhase.UNTAP]: 'Untap',
  [GamePhase.UPKEEP]: 'Upkeep',
  [GamePhase.DRAW]: 'Draw',
  [GamePhase.PRECOMBAT_MAIN]: 'Main 1',
  [GamePhase.BEGINNING_OF_COMBAT]: 'Begin Combat',
  [GamePhase.DECLARE_ATTACKERS]: 'Attackers',
  [GamePhase.DECLARE_BLOCKERS]: 'Blockers',
  [GamePhase.FIRST_STRIKE_DAMAGE]: 'First Strike',
  [GamePhase.COMBAT_DAMAGE]: 'Damage',
  [GamePhase.END_OF_COMBAT]: 'End Combat',
  [GamePhase.POSTCOMBAT_MAIN]: 'Main 2',
  [GamePhase.END_STEP]: 'End Step',
  [GamePhase.CLEANUP]: 'Cleanup',
} as const satisfies Record<GamePhase, string>;
