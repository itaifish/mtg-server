import { GamePhase, GameStatus, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';

export const PHASE_NAMES = {
  [GamePhase.UNTAP]: 'untap step',
  [GamePhase.UPKEEP]: 'upkeep',
  [GamePhase.DRAW]: 'draw step',
  [GamePhase.PRECOMBAT_MAIN]: 'main phase',
  [GamePhase.BEGINNING_OF_COMBAT]: 'beginning of combat',
  [GamePhase.DECLARE_ATTACKERS]: 'declare attackers step',
  [GamePhase.DECLARE_BLOCKERS]: 'declare blockers step',
  [GamePhase.FIRST_STRIKE_DAMAGE]: 'first strike damage step',
  [GamePhase.COMBAT_DAMAGE]: 'combat damage step',
  [GamePhase.END_OF_COMBAT]: 'end of combat',
  [GamePhase.POSTCOMBAT_MAIN]: 'second main phase',
  [GamePhase.END_STEP]: 'end step',
  [GamePhase.CLEANUP]: 'cleanup step',
} as const satisfies Record<GamePhase, string>;

/** What each kind of legal play lets the player do, in the order the hint lists them. */
const PLAY_PHRASES: readonly [LegalActionType, string][] = [
  [LegalActionType.PLAY_LAND, 'play a land'],
  [LegalActionType.CAST_SPELL, 'cast spells'],
  [LegalActionType.ACTIVATE_ABILITY, 'activate abilities'],
];

export const OPENING_HAND_HINT =
  'Before the first turn: use a card from your opening hand below, or pass to start the game without it.';

function joinWithOr(phrases: string[]): string {
  if (phrases.length <= 1) return phrases.join('');
  return `${phrases.slice(0, -1).join(', ')} or ${phrases[phrases.length - 1]}`;
}

/**
 * One plain sentence or two that tell the player what they can do right now
 * and how to move the game on.
 */
export function turnHint(
  state: GetGameStateResponse,
  playerId: string,
  legalActions: readonly LegalAction[],
): string {
  if (state.status !== GameStatus.IN_PROGRESS) return '';
  const opponent = state.players.find((player) => player.playerId !== playerId);
  const opponentName = opponent?.name ?? 'your opponent';

  if (state.pendingDecision) {
    return state.pendingDecision.playerId === playerId
      ? 'Answer the question on screen to continue.'
      : `Waiting for ${opponentName} to make a choice.`;
  }

  if (state.awaitingDecision && state.awaitingDecision.playerId !== playerId) {
    return `Waiting for ${opponentName} to make a choice.`;
  }

  // CR 103.6: opening-hand actions come before the first turn and need no priority.
  if (legalActions.some((action) => action.actionType === LegalActionType.REVEAL_OPENING_HAND)) {
    return OPENING_HAND_HINT;
  }

  const isMyTurn = state.activePlayerId === playerId;
  const phaseName = state.phase ? PHASE_NAMES[state.phase] : 'turn';
  const whose = isMyTurn ? 'Your turn' : `${opponentName}'s turn`;

  if (state.priorityPlayerId !== playerId) {
    return `${whose}: ${phaseName}. Waiting for ${opponentName} to act.`;
  }

  if (legalActions.length > 0 && legalActions.every((action) => action.actionType === LegalActionType.CONCEDE)) {
    return `${whose}: ${phaseName}. Waiting for ${opponentName} to make a choice.`;
  }

  if (legalActions.some((action) => action.actionType === LegalActionType.DECLARE_BLOCKERS)) {
    return `${opponentName} is attacking. Choose blockers, or confirm with none to take the damage.`;
  }

  if (legalActions.some((action) => action.actionType === LegalActionType.DECLARE_ATTACKERS)) {
    return 'Combat: choose which creatures attack, or confirm with none to skip combat.';
  }

  const topOfStack = state.stack?.[state.stack.length - 1];
  const kinds = new Set(legalActions.map((action) => action.actionType));
  const plays = PLAY_PHRASES.filter(([kind]) => kinds.has(kind)).map(([, phrase]) => phrase);

  if (topOfStack) {
    const respond = plays.length > 0 ? `You can ${joinWithOr(plays)} in response, or pass` : 'Pass';
    return `${topOfStack.name} is on the stack. ${respond} to let it resolve.`;
  }

  if (plays.length === 0) {
    return `${whose}: ${phaseName}. You have nothing to play right now. Pass to move on.`;
  }
  return `${whose}: ${phaseName}. You can ${joinWithOr(plays)}. Pass when you are done.`;
}
