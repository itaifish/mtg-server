import type { GetGameStateResponse, PendingDecisionInfo, StackEntryInfo } from '@/types/api';

const SERVER_ABILITY_NAME_SUFFIX = ' ability';

export interface DecisionSource {
  name: string;
  abilityText?: string;
}

export function nextAskingAbility(
  previous: GetGameStateResponse | null,
  next: GetGameStateResponse | null,
  held: StackEntryInfo | null,
): StackEntryInfo | null {
  if (!next?.pendingDecision || !previous || previous.gameId !== next.gameId) return null;
  const before = previous.stack ?? [];
  const after = next.stack ?? [];
  if (after.length < before.length) {
    const left = before[before.length - 1];
    return left.abilityText ? left : null;
  }
  return previous.pendingDecision ? held : null;
}

export function decisionSource(
  pending: PendingDecisionInfo,
  askingAbility: StackEntryInfo | null,
): DecisionSource | undefined {
  const name = pending.sourceName;
  if (!name || pending.prompt.includes(name)) return undefined;
  const sawItAsk = askingAbility?.name === `${name}${SERVER_ABILITY_NAME_SUFFIX}`;
  return { name, abilityText: sawItAsk ? askingAbility.abilityText : undefined };
}
