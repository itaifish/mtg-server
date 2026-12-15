import { GamePhase } from '@/types/enums';

const STORAGE_KEY = 'mtg-phase-stops';

/** CR 500.1: the steps and phases of a turn, in the order they happen. */
export const PHASE_ORDER: readonly GamePhase[] = [
  GamePhase.UNTAP,
  GamePhase.UPKEEP,
  GamePhase.DRAW,
  GamePhase.PRECOMBAT_MAIN,
  GamePhase.BEGINNING_OF_COMBAT,
  GamePhase.DECLARE_ATTACKERS,
  GamePhase.DECLARE_BLOCKERS,
  GamePhase.FIRST_STRIKE_DAMAGE,
  GamePhase.COMBAT_DAMAGE,
  GamePhase.END_OF_COMBAT,
  GamePhase.POSTCOMBAT_MAIN,
  GamePhase.END_STEP,
  GamePhase.CLEANUP,
];

/**
 * The next phase the player asked to stop at, counted from the phase after
 * `current`. The search wraps into the next turn, so with one stop set the
 * answer is that phase even when it is the current one. `null` with no stops.
 */
export function nextStopPhase(
  current: GamePhase | undefined,
  stops: readonly GamePhase[],
): GamePhase | null {
  if (stops.length === 0) return null;
  const start = current ? PHASE_ORDER.indexOf(current) : -1;
  for (let offset = 1; offset <= PHASE_ORDER.length; offset++) {
    const phase = PHASE_ORDER[(start + offset) % PHASE_ORDER.length];
    if (stops.includes(phase)) return phase;
  }
  return null;
}

/** The stops the player saved in this browser, in turn order. Empty when nothing valid is saved. */
export function loadPhaseStops(): GamePhase[] {
  try {
    const saved: unknown = JSON.parse(globalThis.localStorage?.getItem(STORAGE_KEY) ?? '[]');
    if (!Array.isArray(saved)) return [];
    return PHASE_ORDER.filter((phase) => saved.includes(phase));
  } catch {
    return [];
  }
}

export function savePhaseStops(stops: readonly GamePhase[]): void {
  try {
    globalThis.localStorage?.setItem(STORAGE_KEY, JSON.stringify(stops));
  } catch {
    // Storage is full or blocked. The stops still apply until the page reloads.
  }
}
