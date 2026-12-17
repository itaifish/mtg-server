import { LegalActionType } from '@/types/enums';
import type { ActivateManaAbilityAction } from '@/types/actions';
import type { PermanentInfo } from '@/types/api';
import type { AbilityCostInfo, AbilityCostKind, LegalAction } from '@/types/models';

/** After one of these costs is paid, the source is tapped or gone. */
const COSTS_THAT_USE_THE_SOURCE: ReadonlySet<AbilityCostKind> = new Set(['TAP', 'SACRIFICE_SELF']);

/** The source of an ability, with the costs of the ability other than mana. */
export interface AbilitySource {
  objectId?: number;
  costs?: readonly AbilityCostInfo[];
}

/**
 * The actions of `actions` that can help pay for the ability of `source`.
 * CR 602.2b: Urza's Saga tapped for {C} cannot pay the {T} of its
 * "{2}, {T}" ability, so the mana abilities of the source are left out when
 * the ability taps or sacrifices it.
 */
export function withoutManaOfSource<T extends LegalAction>(
  source: AbilitySource | null | undefined,
  actions: T[],
): T[] {
  const usesSource = (source?.costs ?? []).some((cost) => COSTS_THAT_USE_THE_SOURCE.has(cost.kind));
  if (!source || !usesSource) return actions;
  return actions.filter((action) =>
    action.actionType !== LegalActionType.ACTIVATE_MANA_ABILITY || action.objectId !== source.objectId);
}

/**
 * CR 602.2b, 601.2h: the permanents `ability` may sacrifice while its mana
 * pays for `payingFor`. Gilded Goose cannot sacrifice the Food whose
 * ability the mana is for, since the Food must still be there to activate.
 * A tapped permanent comes first and then the oldest, which is the order
 * the server picks in.
 */
export function sacrificeCandidatesFor(
  ability: LegalAction,
  payingFor: number | undefined,
  battlefield: readonly PermanentInfo[] = [],
): number[] {
  const tapped = new Set(battlefield.filter((permanent) => permanent.tapped).map((permanent) => permanent.objectId));
  return (ability.sacrificeCandidates ?? [])
    .filter((candidate) => candidate !== payingFor)
    .sort((a, b) => Number(tapped.has(b)) - Number(tapped.has(a)) || a - b);
}

/**
 * CR 602.2b, 601.2h: the actions of `actions` that can help pay for the
 * spell or ability of `source`. Each mana ability lists only the permanents
 * it may sacrifice for this payment.
 */
export function manaAbilitiesPayingFor<T extends LegalAction>(
  source: AbilitySource | null | undefined,
  actions: T[],
  battlefield?: readonly PermanentInfo[],
): T[] {
  return withoutManaOfSource(source, actions).map((action) => (
    action.sacrificeCandidates
      ? { ...action, sacrificeCandidates: sacrificeCandidatesFor(action, source?.objectId, battlefield) }
      : action
  ));
}

export type ManaAbilitySacrifice = Pick<ActivateManaAbilityAction, 'chosenPermanent' | 'payingFor'>;

export interface ManaAbilityActivation {
  legalActions: readonly LegalAction[];
  objectId: number;
  abilityIndex: number;
  payingFor?: number;
  chosenPermanent?: number;
  battlefield?: readonly PermanentInfo[];
}

/**
 * CR 605.3a, 601.2h: what a mana ability activated to pay for `payingFor`
 * sends about its sacrifice. The chosen permanent is never the object being
 * paid for. With nothing being paid for, a valid `chosenPermanent` is sent
 * and otherwise the server picks the permanent.
 */
export function manaAbilitySacrifice(activation: ManaAbilityActivation): ManaAbilitySacrifice {
  const { legalActions, objectId, abilityIndex, payingFor, battlefield } = activation;
  const ability = legalActions.find((action) =>
    action.actionType === LegalActionType.ACTIVATE_MANA_ABILITY
    && action.objectId === objectId
    && (action.abilityIndex ?? 0) === abilityIndex);
  const candidates = ability ? sacrificeCandidatesFor(ability, payingFor, battlefield) : [];
  const planned = activation.chosenPermanent;
  const valid = planned !== undefined && candidates.includes(planned) ? planned : undefined;
  if (payingFor === undefined) return valid === undefined ? {} : { chosenPermanent: valid };
  const chosenPermanent = valid ?? candidates[0];
  return chosenPermanent === undefined ? { payingFor } : { payingFor, chosenPermanent };
}

/** A permanent a mana ability may sacrifice, with the words that name it to the player. */
export interface SacrificeCandidate {
  objectId: number;
  label: string;
}

const TAPPED_NOTE = ', tapped';

/**
 * The names of `candidates` as the player sees them. Permanents with the
 * same name also show their object number, so two Foods read "Food #30" and
 * "Food #31".
 */
export function sacrificeCandidateLabels(
  candidates: readonly number[],
  battlefield: readonly PermanentInfo[] = [],
): SacrificeCandidate[] {
  const byId = new Map(battlefield.map((permanent) => [permanent.objectId, permanent]));
  const nameOf = (objectId: number) => byId.get(objectId)?.name ?? `#${objectId}`;
  const nameCounts = new Map<string, number>();
  candidates.forEach((objectId) => {
    const name = nameOf(objectId);
    nameCounts.set(name, (nameCounts.get(name) ?? 0) + 1);
  });
  return candidates.map((objectId) => {
    const name = nameOf(objectId);
    const shared = (nameCounts.get(name) ?? 0) > 1 && byId.has(objectId);
    const tapped = byId.get(objectId)?.tapped ? TAPPED_NOTE : '';
    return { objectId, label: `${shared ? `${name} #${objectId}` : name}${tapped}` };
  });
}

const SACRIFICE_WORD = 'Sacrifice';
const COST_SEPARATOR = ', ';

/** The words for sacrificing `candidate`, such as "Sacrifice Food #30". */
export function sacrificeText(candidate: SacrificeCandidate): string {
  return `${SACRIFICE_WORD} ${candidate.label}`;
}

/**
 * CR 602.2b: the costs of a mana ability other than mana, as one line. When
 * only one permanent can be sacrificed, the line names it.
 */
export function manaAbilityCostText(
  ability: LegalAction,
  candidates: readonly SacrificeCandidate[],
): string {
  return (ability.costs ?? [])
    .map((cost) => (cost.kind === 'SACRIFICE' && candidates.length === 1
      ? sacrificeText(candidates[0])
      : cost.description))
    .join(COST_SEPARATOR);
}
