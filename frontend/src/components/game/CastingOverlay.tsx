import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { useUiStore } from '@/stores/uiStore';
import type { PendingCast } from '@/stores/uiStore';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useGameActions } from '@/hooks/useGameActions';
import { CastWay, LegalActionType, ManaType } from '@/types/enums';
import { ManaPoolDisplay, EMPTY_POOL } from './ManaPoolDisplay';
import { ManaCost } from './ManaCost';
import { Button, WithShortcut } from '@/components/shared';
import { hasOpenDialog, shortcutFor, shortcutProps, useNumberShortcuts } from '@/hooks/useNumberShortcuts';
import { AUTOFOCUS_ATTRIBUTE, useOverlayFocus } from '@/hooks/useOverlayFocus';
import {
  buildManaPayment,
  canPayManaCost,
  lifeCost,
  nextManaTap,
  phyrexianSymbolCount,
  PHYREXIAN_LIFE,
  xSymbolCount,
  canPayWithConvokeMana,
  costWithOptionalCosts,
  maxXWithConvokeMana,
  poolWithSources,
} from '@/utils/manaPayment';
import type { CastChoices, ConvokeMana } from '@/utils/manaPayment';
import { manaAbilitiesPayingFor } from '@/utils/abilityManaSources';
import { CastChoicesPanel } from './CastChoicesPanel';
import { abilityPurposeFor, costCardOf, hasRestrictedMana, spendPurposeFor } from './castPurpose';
import { useCardOracle } from './useCardOracle';
import { useCardOracles } from './useCardOracles';
import { aboveGameControls } from '@/hooks/useHeightVariable';
import {
  ALTERNATIVE_COST_LABELS,
  alternativeCostCondition,
  alternativeCostOf,
  freeAlternativeXLimit,
  optionalCostsOf,
  onlyAlternativeCost,
  otherAlternativeCosts,
} from './alternativeCost';
import { costForTargets, isTargetSelected } from './targeting';
import { listsSeveralControllers, targetChoiceLabel } from './targetChoiceLabel';
import { candidatesFor } from './targetCandidates';
import { targetRelationHint } from './targetRelationHint';
import { fewestTargetsFor, targetCountHint } from './targetCount';
import { limitTargetsToX, smallestTargetX, targetsLimitedByX, X_TARGET_NOTE, xTargetHint } from './xTargetLimit';
import { legalTargetLists, targetRelations } from '@/utils/targetLegality';
import { displayCost } from '@/utils/displayCost';
import { convokeCreatures, hasConvoke } from '@/utils/convoke';
import type { SpellTarget } from '@/types/actions';
import type { CardColor, PendingDecisionInfo, PermanentInfo } from '@/types/api';
import type { AlternativeCost, LegalAction, OptionalCost } from '@/types/models';

const CONTROLS_FALLBACK_PX = 52;
const OVERLAY_GAP_PX = 8;
const OVERLAY_BOTTOM = aboveGameControls(CONTROLS_FALLBACK_PX, OVERLAY_GAP_PX);

const AUTO_TAP_BLOCKED_MESSAGE =
  'Auto-tap cannot cover this cost. Tap lands yourself or cancel.';
const TARGET_COST_LABEL = 'Cost with these targets:';
const CONFIRM_TARGETS_LABEL = 'Confirm Targets';
const CAST_AS_CREATURE_LABEL = 'Cast as a creature';
const BESTOW_LABEL = 'Bestow onto a creature';
const NO_BESTOW_TARGET_HINT = 'No creature can be the target.';
export const BESTOW_PAY_HINT =
  'The bestow cost is paid from your mana pool. Tap lands for it under Mana Abilities, then confirm.';
const NO_MANA_SENT: string[] = [];
const NO_CREATURES: PermanentInfo[] = [];
const NO_X = 0;
const MANA_TYPE_BY_CARD_COLOR = {
  WHITE: ManaType.WHITE,
  BLUE: ManaType.BLUE,
  BLACK: ManaType.BLACK,
  RED: ManaType.RED,
  GREEN: ManaType.GREEN,
} as const satisfies Record<CardColor, ManaType>;
const OPTIONAL_COSTS_HINT = 'Choose the optional costs to pay with this spell, then continue. Press Esc to cancel.';
const OPTIONAL_TOTAL_LABEL = 'Total cost:';
const OPTIONAL_PAID_LABEL = 'Optional costs:';
const NOT_ENOUGH_MANA_HINT = 'Your mana pool and untapped lands cannot pay this cost too.';
const LABEL_SEPARATOR = ', ';
const ZERO_MANA_SYMBOL = '{0}';
const NO_OPTIONAL_COSTS: OptionalCost[] = [];
const NO_INDEXES: number[] = [];
const NO_OFFERS: OptionalOffer[] = [];
const CONVOKE_PAY_HINT =
  'Tap lands to add mana, then confirm. The game then asks which creatures to tap for convoke.';

export const CONFIRM_NEXT_STEP = 'Confirm to go ahead.';
export const TARGETS_NEXT_STEP = 'Choose targets to go ahead.';

export function payHint(
  bestowCostUnknown: boolean,
  manaCost: readonly string[],
  convokePays: boolean,
  poolPays = false,
  nextStep: string = CONFIRM_NEXT_STEP,
): string {
  if (bestowCostUnknown) return BESTOW_PAY_HINT;
  if (convokePays) return CONVOKE_PAY_HINT;
  // CR 107.4b: {0} is generic mana of amount zero, so it needs no mana.
  if (!manaCost.some((symbol) => symbol !== ZERO_MANA_SYMBOL)) return `No mana is needed. ${nextStep}`;
  return poolPays ? `Your mana pool pays this cost. ${nextStep}` : 'Tap lands to add mana, then confirm.';
}

/** The way the player chose in the overlay, sent with the cast so the server does not ask which cost to pay. */
function castWayOf(choice: BestowChoice | null): CastWay | undefined {
  if (!choice) return undefined;
  return choice.bestowed ? CastWay.BESTOW : CastWay.NORMAL;
}

function abilityKey(ability: LegalAction): string {
  return `${ability.objectId}:${ability.abilityIndex ?? 0}`;
}

function asksForNumber(pending: PendingDecisionInfo | undefined, playerId: string | null): boolean {
  return pending !== undefined && pending.playerId === playerId && 'chooseNumber' in pending.decision;
}

/** The steps of paying for a spell or ability. Keyboard focus follows a change of step. */
const CastStage = {
  WAY: 'way',
  OPTIONAL: 'optional',
  CHOICES: 'choices',
  AUTO_TAP: 'auto-tap',
  TARGETS: 'targets',
  PAY: 'pay',
} as const;

const AUTOFOCUS = { [AUTOFOCUS_ATTRIBUTE]: '' };

interface CastingFrameProps {
  /** Names the spell or ability for a screen reader. */
  label: string;
  stage: string;
  children: ReactNode;
}

/**
 * Holds every step of a cast in one element, so keyboard focus moves into the
 * step on screen and goes back to the Actions list when the cast ends. The
 * number keys press the numbered targets.
 */
function CastingFrame({ label, stage, children }: CastingFrameProps) {
  const ref = useOverlayFocus<HTMLDivElement>({ active: true, stage });
  useNumberShortcuts(ref, hasOpenDialog);
  return (
    <div ref={ref} role="group" aria-label={label} tabIndex={-1} className="casting-frame">
      {children}
    </div>
  );
}

/** What the caster announced for one pending cast. */
interface AnnouncedChoices {
  cast: PendingCast;
  x: number;
  phyrexianLife: number;
  confirmed: boolean;
}

/** CR 702.103a: whether the caster bestows one pending cast onto a creature. */
interface BestowChoice {
  cast: PendingCast;
  bestowed: boolean;
}

/** CR 118.9: the cost other than the mana cost and bestow that the caster chose for one pending cast. */
interface AlternativeChoice {
  cast: PendingCast;
  cost: AlternativeCost;
}

const OptionalStep = {
  CHOOSING: 'choosing',
  CONFIRMED: 'confirmed',
  SKIPPED: 'skipped',
} as const;
type OptionalStep = (typeof OptionalStep)[keyof typeof OptionalStep];

/** CR 601.2b: the optional additional costs the caster announced for one pending cast. */
interface OptionalChoice {
  cast: PendingCast;
  indexes: number[];
  step: OptionalStep;
}

interface OptionalOffer {
  cost: OptionalCost;
  chosen: boolean;
  payable: boolean;
}

/** The targets the caster settled on for one pending cast, before paying. */
interface ConfirmedTargets {
  cast: PendingCast;
  targets: SpellTarget[];
}

export function CastingOverlay() {
  const pendingCast = useUiStore((s) => s.pendingCast);
  const cancelCasting = useUiStore((s) => s.cancelCasting);
  const autoTapSetting = useUiStore((s) => s.autoTapLands);
  const [autoPayCast, setAutoPayCast] = useState<PendingCast | null>(null);
  const targetingMode = useUiStore((s) => s.targetingMode);
  const enterTargetingMode = useUiStore((s) => s.enterTargetingMode);
  const exitTargetingMode = useUiStore((s) => s.exitTargetingMode);
  const addTarget = useUiStore((s) => s.addTarget);
  const removeTarget = useUiStore((s) => s.removeTarget);
  const legalActions = useGameStore((s) => s.legalActions);
  const legalActionsCount = useGameStore((s) => s.legalActionsActionCount);
  const gameState = useGameStore((s) => s.gameState);
  const playerId = useLobbyStore((s) => s.playerId);
  const { castSpell, activateAbility, activateManaAbility, isLoading } = useGameActions();
  const attemptedManaAbilities = useRef(new WeakMap<PendingCast, Set<string>>());
  const [announced, setAnnounced] = useState<AnnouncedChoices | null>(null);
  const [confirmedTargets, setConfirmedTargets] = useState<ConfirmedTargets | null>(null);
  const [bestowChoice, setBestowChoice] = useState<BestowChoice | null>(null);
  const [alternativeChoice, setAlternativeChoice] = useState<AlternativeChoice | null>(null);
  const [optionalChoice, setOptionalChoice] = useState<OptionalChoice | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const lastTapActionCount = useRef<number | null>(null);
  const actionCount = gameState?.actionCount;
  const autoTapLands = autoTapSetting || (pendingCast !== null && autoPayCast === pendingCast);

  const attemptedFor = useCallback((cast: PendingCast): Set<string> => {
    let attempted = attemptedManaAbilities.current.get(cast);
    if (!attempted) {
      attempted = new Set<string>();
      attemptedManaAbilities.current.set(cast, attempted);
    }
    return attempted;
  }, []);

  const isAbility = pendingCast?.abilityIndex !== undefined;
  const battlefield = gameState?.battlefield;
  const manaAbilities = useMemo(
    () => manaAbilitiesPayingFor(
      isAbility ? { objectId: pendingCast.objectId, costs: pendingCast.abilityCosts } : null,
      legalActions.filter(
        (action) => action.actionType === LegalActionType.ACTIVATE_MANA_ABILITY && action.objectId != null,
      ),
      battlefield,
    ),
    [legalActions, isAbility, pendingCast, battlefield],
  );
  const player = gameState?.players.find((candidate) => candidate.playerId === playerId);
  const pool = player?.manaPool ?? EMPTY_POOL;
  const listedCost = useMemo(() => pendingCast?.manaCost ?? [], [pendingCast]);
  const targetCosts = useMemo(() => pendingCast?.targetCosts ?? [], [pendingCast]);
  const bestowTarget = pendingCast?.bestowTarget;
  const wayChosen = pendingCast && bestowChoice?.cast === pendingCast ? bestowChoice : null;
  const awaitingWay = bestowTarget !== undefined && wayChosen === null;
  const bestowed = wayChosen?.bestowed ?? false;
  const targetReqs = useMemo(
    () => (bestowed && bestowTarget ? [bestowTarget] : pendingCast?.targetRequirements ?? []),
    [bestowed, bestowTarget, pendingCast],
  );
  const needsTargets = targetReqs.length > 0;
  const fewestTargets = fewestTargetsFor(targetReqs.length, bestowed ? undefined : pendingCast?.fewestTargets);
  // CR 601.2c, 601.2f: the targets come before the payment when they change the cost.
  const targetsSetCost = needsTargets && targetCosts.length > 0;
  const costTargets = pendingCast && confirmedTargets?.cast === pendingCast ? confirmedTargets.targets : null;
  const awaitingTargets = targetsSetCost && costTargets === null;

  const card = costCardOf(gameState, pendingCast?.objectId, isAbility);
  const restrictedManaInPlay = hasRestrictedMana(pool)
    || manaAbilities.some((ability) => hasRestrictedMana(ability.manaProduced));
  const untappedCreatures = useMemo(
    () => (pendingCast && !isAbility ? convokeCreatures(battlefield, playerId) : NO_CREATURES),
    [pendingCast, isAbility, battlefield, playerId],
  );
  // Convoke is not on the legal action, so the card text says whether the
  // client must let the caster tap creatures for the cost.
  const mayUseConvoke = untappedCreatures.length > 0;
  const needsOracle = (restrictedManaInPlay || mayUseConvoke) && card?.oracleId !== undefined;
  // The Actions list starts a cast with its button label as the card name when
  // the card is not in the zones it reads, so the hand card names the lookup.
  const { data: oracle } = useCardOracle(needsOracle ? card?.name ?? pendingCast?.cardName : undefined);
  const bestowCost = useMemo(
    () => alternativeCostOf(legalActions, pendingCast?.objectId, CastWay.BESTOW),
    [legalActions, pendingCast],
  );
  // A bestowed cast sends an empty payment, and the server pays the bestow
  // cost from the mana pool after it asks for any other cost, such as
  // evidence. When the legal action lists no bestow cost, the overlay
  // leaves the tapping to the player.
  const bestowCostUnknown = bestowed && bestowCost === undefined;
  const otherCosts = useMemo(
    () => (isAbility ? [] : otherAlternativeCosts(legalActions, pendingCast?.objectId)),
    [isAbility, legalActions, pendingCast],
  );
  // CR 601.2b: a card in hand with a mana cost can always be cast for it, so
  // the overlay names that way and the server does not ask again.
  const inHand = gameState?.hand?.some((handCard) => handCard.objectId === pendingCast?.objectId) ?? false;
  // CR 702.34a: a flashback card in a graveyard has one way to be cast, so the overlay takes it.
  const onlyWay = pendingCast && !inHand ? onlyAlternativeCost(otherCosts, listedCost) : null;
  const alternative = pendingCast && alternativeChoice?.cast === pendingCast ? alternativeChoice.cost : onlyWay;
  const manaCostWay = otherCosts.length > 0 && inHand && listedCost.length > 0 ? CastWay.NORMAL : undefined;
  const optionalCosts = useMemo(
    () => (isAbility ? NO_OPTIONAL_COSTS : optionalCostsOf(legalActions, pendingCast?.objectId)),
    [isAbility, legalActions, pendingCast],
  );
  const optional = pendingCast && optionalChoice?.cast === pendingCast ? optionalChoice : null;
  const optionalStep = optional?.step ?? OptionalStep.CHOOSING;
  const chosenOptional = useMemo(
    () => optionalCosts.filter((cost) => optional?.indexes.includes(cost.index) ?? false),
    [optionalCosts, optional],
  );
  const isListedCost = !bestowed && !alternative && !costTargets;
  const costBeforeOptional = useMemo(
    () => {
      if (bestowed) return bestowCost ?? NO_MANA_SENT;
      if (alternative) return alternative.manaCost;
      return costTargets ? costForTargets(listedCost, targetCosts, costTargets) : listedCost;
    },
    [bestowed, bestowCost, alternative, costTargets, listedCost, targetCosts],
  );
  // CR 601.2b, 601.2f: the optional costs announced before paying are part of the total cost.
  const manaCost = useMemo(
    () => (chosenOptional.length > 0
      ? costWithOptionalCosts(costBeforeOptional, chosenOptional, isListedCost)
      : costBeforeOptional),
    [costBeforeOptional, chosenOptional, isListedCost],
  );
  const purpose = useMemo(() => {
    // CR 106.6: cycling a creature card is an ability, not a creature spell.
    if (isAbility) return abilityPurposeFor(card, oracle);
    const castPurpose = spendPurposeFor(card, oracle);
    // CR 702.103b: a bestowed spell is an Aura spell, not a creature spell.
    return bestowed ? { ...castPurpose, isCreatureSpell: false } : castPurpose;
  }, [isAbility, card, oracle, bestowed]);

  const current = pendingCast && announced?.cast === pendingCast ? announced : null;
  const xCount = xSymbolCount(manaCost);
  const convoke = !isAbility && hasConvoke(oracle?.oracleText);
  const convokePermanents = convoke ? untappedCreatures : NO_CREATURES;
  const convokeNames = useMemo(
    () => [...new Set(
      convokePermanents.filter((permanent) => permanent.colors === undefined).map((permanent) => permanent.name),
    )].sort(),
    [convokePermanents],
  );
  const convokeOracles = useCardOracles(convokeNames);
  // CR 702.51a, 105.2: a creature pays for convoke by the colors it has now.
  // A token has no card text, and a server older than the colors field sends
  // none, so the card text is read only then.
  const convokeMana: ConvokeMana = useMemo(
    () => convokePermanents.map((permanent) => ({
      objectId: permanent.objectId,
      mana: (permanent.colors ?? convokeOracles.get(permanent.name)?.colors ?? [])
        .map((color) => MANA_TYPE_BY_CARD_COLOR[color]),
    })),
    [convokePermanents, convokeOracles],
  );
  const xLimitsTargets = xCount > 0 && targetsLimitedByX(pendingCast?.abilityDescription);
  const xMin = xLimitsTargets && fewestTargets > 0 && gameState
    ? smallestTargetX(targetReqs, gameState) ?? NO_X
    : NO_X;
  const phyrexianCount = phyrexianSymbolCount(manaCost);
  const needsChoices = xCount > 0 || phyrexianCount > 0;
  const choicesMade = !needsChoices || (current?.confirmed ?? false);
  const lifeTotal = player?.lifeTotal;
  const choices: CastChoices = useMemo(() => ({
    x: Math.max(current?.x ?? NO_X, xMin),
    phyrexianLife: current?.phyrexianLife ?? 0,
    purpose,
    lifeTotal,
  }), [current, xMin, purpose, lifeTotal]);
  const offeredReqs = useMemo(
    () => (xLimitsTargets && gameState ? limitTargetsToX(targetReqs, gameState, choices.x) : targetReqs),
    [xLimitsTargets, gameState, targetReqs, choices.x],
  );
  const choosingOptional = optionalCosts.length > 0 && optionalStep === OptionalStep.CHOOSING;
  const optionalOffers = useMemo(() => {
    if (!choosingOptional) return NO_OFFERS;
    const sources = poolWithSources(pool, manaAbilities, purpose);
    return optionalCosts.map((cost): OptionalOffer => {
      const chosen = chosenOptional.includes(cost);
      const withCost = costWithOptionalCosts(costBeforeOptional, [...chosenOptional, cost], isListedCost);
      return { cost, chosen, payable: chosen || canPayManaCost(withCost, sources, choices) };
    });
  }, [choosingOptional, pool, manaAbilities, purpose, optionalCosts, chosenOptional, costBeforeOptional, isListedCost, choices]);
  const legalActionsAreCurrent = legalActionsCount !== null && legalActionsCount === actionCount;
  const spendPurposeKnown = !restrictedManaInPlay || card?.oracleId === undefined || oracle !== null;
  const noOptionalCostPayable = choosingOptional && !awaitingWay && legalActionsAreCurrent && spendPurposeKnown
    && !optionalOffers.some((offer) => offer.payable);
  if (pendingCast && noOptionalCostPayable) {
    setOptionalChoice({ cast: pendingCast, indexes: NO_INDEXES, step: OptionalStep.SKIPPED });
  }
  const awaitingOptional = choosingOptional && !noOptionalCostPayable;
  const canPay = canPayManaCost(manaCost, pool, choices);
  const canPayWithConvoke = convoke
    && canPayWithConvokeMana(manaCost, pool, convokeMana, choices);
  const canCast = canPay || canPayWithConvoke;
  // The server takes the creatures for convoke after the cast is sent, so it
  // pays the pool itself instead of receiving the client's partial payment.
  const paysWithConvoke = !canPay && canPayWithConvoke;

  const updateAnnounced = useCallback((change: Partial<Omit<AnnouncedChoices, 'cast'>>) => {
    if (!pendingCast) return;
    setAnnounced((previous) => {
      const base = previous?.cast === pendingCast
        ? previous
        : { cast: pendingCast, x: 0, phyrexianLife: 0, confirmed: false };
      return { ...base, ...change };
    });
  }, [pendingCast]);

  const doSubmit = useCallback(async (targets?: SpellTarget[]) => {
    if (!pendingCast) return;
    const payment = pendingCast.manaCost && !bestowed && !paysWithConvoke
      ? buildManaPayment(manaCost, pool, choices)
      : [];
    const x = xSymbolCount(manaCost) > 0 ? choices.x : undefined;
    const { setAnnouncedX } = useUiStore.getState();
    setSubmitting(true);
    try {
      if (pendingCast.abilityIndex !== undefined) {
        // An ability carries no X field, so the server may still ask for X with a ChooseNumber.
        setAnnouncedX(x ?? null);
        await activateAbility(pendingCast.objectId, pendingCast.abilityIndex, payment, targets);
      } else {
        setAnnouncedX(null);
        const way = alternative?.castWay ?? castWayOf(wayChosen) ?? manaCostWay;
        if (optionalCosts.length > 0) {
          const paid = chosenOptional.map((cost) => cost.index);
          await castSpell(pendingCast.objectId, payment, targets, x, way, paid);
        } else {
          await (way ? castSpell(pendingCast.objectId, payment, targets, x, way) : castSpell(pendingCast.objectId, payment, targets, x));
        }
      }
    } finally {
      setSubmitting(false);
    }
    if (!asksForNumber(useGameStore.getState().gameState?.pendingDecision, playerId)) setAnnouncedX(null);
    exitTargetingMode();
    cancelCasting();
  }, [pendingCast, bestowed, manaCost, pool, choices, castSpell, activateAbility, exitTargetingMode, cancelCasting, playerId, wayChosen, alternative, manaCostWay, paysWithConvoke, optionalCosts, chosenOptional]);

  const chooseTargets = useCallback(() => {
    enterTargetingMode({
      actionType: LegalActionType.CAST_SPELL,
      requiredTargets: offeredReqs.length,
      legalTargets: legalTargetLists(offeredReqs),
      relations: targetRelations(offeredReqs),
    });
  }, [offeredReqs, enterTargetingMode]);

  const proceedAfterMana = useCallback(() => {
    if (costTargets) {
      void doSubmit(costTargets);
    } else if (needsTargets) {
      chooseTargets();
    } else {
      void doSubmit();
    }
  }, [costTargets, needsTargets, chooseTargets, doSubmit]);

  const confirmTargets = useCallback((targets: SpellTarget[]) => {
    if (!pendingCast) return;
    setConfirmedTargets({ cast: pendingCast, targets });
    exitTargetingMode();
  }, [pendingCast, exitTargetingMode]);

  useEffect(() => {
    if (pendingCast && !awaitingWay && !awaitingOptional && choicesMade && awaitingTargets && !targetingMode) chooseTargets();
  }, [pendingCast, awaitingWay, awaitingOptional, choicesMade, awaitingTargets, targetingMode, chooseTargets]);

  const tap = useCallback(async (
    objectId: number,
    abilityIndex: number,
    seenActionCount: number,
    chosenPermanent?: number,
  ) => {
    lastTapActionCount.current = seenActionCount;
    setSubmitting(true);
    try {
      await (chosenPermanent === undefined
        ? activateManaAbility(objectId, abilityIndex)
        : activateManaAbility(objectId, abilityIndex, chosenPermanent));
    } finally {
      // A tap the server refused leaves the action count unchanged. The next source may then be tried.
      if (useGameStore.getState().gameState?.actionCount === seenActionCount) lastTapActionCount.current = null;
      setSubmitting(false);
    }
  }, [activateManaAbility]);

  useEffect(() => {
    if (!pendingCast || awaitingWay || awaitingOptional || bestowCostUnknown || !autoTapLands || targetingMode || awaitingTargets || !choicesMade || isLoading || submitting) return;

    if (canPay || canPayWithConvoke) {
      proceedAfterMana();
      return;
    }

    // A poll can rerun this effect before a tap's result arrives. Tap at most once per game action.
    if (actionCount === undefined || lastTapActionCount.current === actionCount) return;
    const attempted = attemptedFor(pendingCast);
    const remaining = manaAbilities.filter((ability) => !attempted.has(abilityKey(ability)));
    const next = nextManaTap(manaCost, pool, remaining, choices, convokeMana);
    if (next?.ability.objectId != null) {
      attempted.add(abilityKey(next.ability));
      void tap(next.ability.objectId, next.ability.abilityIndex ?? 0, actionCount, next.chosenPermanent);
    }
  }, [
    pendingCast,
    awaitingWay,
    awaitingOptional,
    bestowCostUnknown,
    autoTapLands,
    targetingMode,
    awaitingTargets,
    choicesMade,
    isLoading,
    submitting,
    canPay,
    canPayWithConvoke,
    actionCount,
    manaCost,
    pool,
    choices,
    manaAbilities,
    convokeMana,
    tap,
    proceedAfterMana,
    attemptedFor,
  ]);

  const handleCancel = () => {
    exitTargetingMode();
    cancelCasting();
  };

  if (!pendingCast) return null;

  const verb = isAbility ? 'Activate' : 'Cast';
  const heading = isAbility
    ? `Activating ${pendingCast.cardName}${pendingCast.abilityDescription ? `: ${pendingCast.abilityDescription}` : ''}`
    : `Casting: ${pendingCast.cardName}${alternative ? ` (${ALTERNATIVE_COST_LABELS[alternative.castWay]})` : ''}`;

  if (awaitingWay) {
    const hasBestowTarget = bestowTarget.legalTargets === undefined || bestowTarget.legalTargets.length > 0;
    return (
      <CastingFrame label={heading} stage={CastStage.WAY}>
        <div className="casting-panel" style={{
          position: 'absolute', bottom: OVERLAY_BOTTOM, left: '50%', transform: 'translateX(-50%)',
          background: 'var(--color-surface)', border: '1px solid var(--color-border)',
          borderRadius: 'var(--radius)', padding: '12px 16px', zIndex: 40,
          display: 'flex', flexDirection: 'column', gap: '8px', minWidth: 'min(280px, 90vw)',
          boxShadow: '0 4px 20px rgba(0,0,0,0.5)',
        }}>
          <div style={{ fontSize: '0.9rem', fontWeight: 600 }}>{heading}</div>
          <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>
            {pendingCast.cardName} has bestow. A bestowed spell targets a creature and enchants it. Press Esc to cancel.
          </div>
          <div style={{ display: 'flex', gap: '6px', justifyContent: 'flex-end', flexWrap: 'wrap' }}>
            <Button variant="secondary" onClick={handleCancel} style={{ fontSize: '0.8rem', padding: '6px 12px' }}>
              Cancel
            </Button>
            <Button
              variant="secondary"
              disabled={!hasBestowTarget}
              title={hasBestowTarget ? undefined : NO_BESTOW_TARGET_HINT}
              onClick={() => setBestowChoice({ cast: pendingCast, bestowed: true })}
              style={{ fontSize: '0.8rem', padding: '6px 12px' }}
            >
              {BESTOW_LABEL}
            </Button>
            <Button
              variant="primary"
              onClick={() => setBestowChoice({ cast: pendingCast, bestowed: false })}
              {...AUTOFOCUS}
              style={{ fontSize: '0.8rem', padding: '6px 12px' }}
            >
              {CAST_AS_CREATURE_LABEL}
            </Button>
          </div>
        </div>
      </CastingFrame>
    );
  }

  if (awaitingOptional) {
    const indexes = optional?.indexes ?? NO_INDEXES;
    const toggle = (index: number) => setOptionalChoice({
      cast: pendingCast,
      indexes: indexes.includes(index) ? indexes.filter((chosen) => chosen !== index) : [...indexes, index],
      step: OptionalStep.CHOOSING,
    });
    const unpayable = optionalOffers.filter((offer) => !offer.payable).map((offer) => offer.cost.label);
    return (
      <CastingFrame label={heading} stage={CastStage.OPTIONAL}>
        <div className="casting-panel" style={{
          position: 'absolute', bottom: OVERLAY_BOTTOM, left: '50%', transform: 'translateX(-50%)',
          background: 'var(--color-surface)', border: '1px solid var(--color-border)',
          borderRadius: 'var(--radius)', padding: '12px 16px', zIndex: 40,
          display: 'flex', flexDirection: 'column', gap: '8px', minWidth: 'min(280px, 90vw)',
          boxShadow: '0 4px 20px rgba(0,0,0,0.5)',
        }}>
          <div style={{ fontSize: '0.9rem', fontWeight: 600 }}>{heading}</div>
          <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>{OPTIONAL_COSTS_HINT}</div>
          <div role="group" aria-label="Optional costs" style={{ display: 'flex', gap: '4px', flexWrap: 'wrap' }}>
            {optionalOffers.map(({ cost, chosen, payable }) => {
              return (
                <Button
                  key={cost.index}
                  variant={chosen ? 'primary' : 'secondary'}
                  aria-pressed={chosen}
                  disabled={!payable}
                  title={payable ? undefined : NOT_ENOUGH_MANA_HINT}
                  onClick={() => toggle(cost.index)}
                  style={{ fontSize: '0.8rem', padding: '6px 12px', display: 'inline-flex', alignItems: 'center', gap: '4px' }}
                >
                  {cost.label}
                  {cost.manaCost.length > 0 && <ManaCost symbols={displayCost(cost.manaCost)} size={14} />}
                </Button>
              );
            })}
          </div>
          {unpayable.length > 0 && (
            <div style={{ fontSize: '0.75rem', color: 'var(--color-text-muted)' }}>
              {unpayable.join(LABEL_SEPARATOR)}: {NOT_ENOUGH_MANA_HINT}
            </div>
          )}
          <div role="status" style={{ display: 'flex', alignItems: 'center', gap: '6px', fontSize: '0.8rem' }}>
            <span>{OPTIONAL_TOTAL_LABEL}</span>
            <ManaCost symbols={displayCost(manaCost)} size={16} />
          </div>
          <div style={{ display: 'flex', gap: '6px', justifyContent: 'flex-end' }}>
            <Button variant="secondary" onClick={handleCancel} style={{ fontSize: '0.8rem', padding: '6px 12px' }}>
              Cancel
            </Button>
            <Button
              variant="primary"
              onClick={() => setOptionalChoice({ cast: pendingCast, indexes, step: OptionalStep.CONFIRMED })}
              {...AUTOFOCUS}
              style={{ fontSize: '0.8rem', padding: '6px 12px' }}
            >
              Continue
            </Button>
          </div>
        </div>
      </CastingFrame>
    );
  }

  if (!choicesMade) {
    const xChoice = () => {
      const payableMax = maxXWithConvokeMana(manaCost, pool, manaAbilities, convokeMana, choices);
      const otherHandManaValues = (gameState?.hand ?? [])
        .filter((handCard) => handCard.objectId !== pendingCast.objectId)
        .map((handCard) => handCard.manaValue ?? 0);
      const freeMax = alternative ? 0 : freeAlternativeXLimit(otherCosts, otherHandManaValues);
      const note = xLimitsTargets ? X_TARGET_NOTE : undefined;
      return { value: choices.x, min: xMin, max: Math.max(payableMax, freeMax), payableMax, note };
    };
    const lifeSymbols = choices.phyrexianLife;
    const affordableLifeSymbols = lifeTotal === undefined
      ? phyrexianCount
      : Math.min(phyrexianCount, Math.floor(lifeTotal / PHYREXIAN_LIFE));
    return (
      <CastingFrame label={heading} stage={CastStage.CHOICES}>
      <CastChoicesPanel
        cardName={pendingCast.cardName}
        manaCost={pendingCast.manaCost}
        x={xCount > 0 ? xChoice() : undefined}
        convoke={convoke}
        phyrexianLife={phyrexianCount > 0
          ? { value: lifeSymbols, max: affordableLifeSymbols, total: phyrexianCount }
          : undefined}
        onXChange={(x) => updateAnnounced({ x })}
        onPhyrexianLifeChange={(phyrexianLife) => updateAnnounced({ phyrexianLife })}
        onContinue={() => updateAnnounced({ confirmed: true })}
        onCancel={handleCancel}
      />
      </CastingFrame>
    );
  }

  const announcement = [
    chosenOptional.length > 0
      ? `${OPTIONAL_PAID_LABEL} ${chosenOptional.map((cost) => cost.label).join(LABEL_SEPARATOR)}`
      : undefined,
    xCount > 0 ? `X = ${choices.x}` : undefined,
    phyrexianCount > 0 ? `Life cost: ${lifeCost(manaCost, choices)}` : undefined,
  ].filter(Boolean).join(', ');

  const skippedOptional = optionalStep === OptionalStep.SKIPPED
    ? optionalCosts.map((cost) => cost.label).join(LABEL_SEPARATOR)
    : undefined;

  const attempted = attemptedFor(pendingCast);
  const untried = manaAbilities.filter((ability) => !attempted.has(abilityKey(ability)));
  const autoPayFound = nextManaTap(manaCost, pool, untried, choices, convokeMana) !== undefined;
  const choosingTargets = targetingMode !== null || awaitingTargets;
  const showAutoTap = autoTapLands && !bestowCostUnknown && !choosingTargets
    && (isLoading || submitting || canPay || canPayWithConvoke || autoPayFound);

  if (showAutoTap) {
    return (
      <CastingFrame label={heading} stage={CastStage.AUTO_TAP}>
        <div role="status" className="casting-panel" style={{
          position: 'absolute', bottom: OVERLAY_BOTTOM, left: '50%', transform: 'translateX(-50%)',
          background: 'var(--color-surface)', border: '1px solid var(--color-border)',
          borderRadius: 'var(--radius)', padding: '12px 16px', zIndex: 40,
          boxShadow: '0 4px 20px rgba(0,0,0,0.5)', fontSize: '0.85rem',
        }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
            <span>Auto-tapping lands for {pendingCast.cardName}</span>
            <ManaCost symbols={displayCost(manaCost)} size={18} />
          </div>
        </div>
      </CastingFrame>
    );
  }

  if (choosingTargets) {
    const selected = targetingMode?.selectedTargets ?? [];
    const allChosen = selected.length >= targetReqs.length;
    const enoughChosen = selected.length >= fewestTargets;
    const candidates = gameState && !allChosen
      ? candidatesFor(gameState, offeredReqs[selected.length], selected)
      : [];
    const relationHint = allChosen
      ? undefined
      : targetRelationHint(offeredReqs[selected.length].relation, selected, selected.length, gameState, playerId);
    const firstOpen = candidates.findIndex((target) => !isTargetSelected(selected, target));
    const everyCandidate = gameState ? targetReqs.flatMap((requirement) => candidatesFor(gameState, requirement)) : [];
    const namesControllers = listsSeveralControllers(everyCandidate, gameState);
    const labelOf = (target: SpellTarget) => targetChoiceLabel(target, gameState, playerId, namesControllers);
    const confirmFocused = allChosen || (enoughChosen && firstOpen === -1);
    return (
      <CastingFrame label={heading} stage={`${CastStage.TARGETS}-${selected.length}`}>
        <div className="casting-panel" style={{
          position: 'absolute', bottom: OVERLAY_BOTTOM, left: '50%', transform: 'translateX(-50%)',
          background: 'var(--color-surface)', border: '1px solid var(--color-gold)',
          borderRadius: 'var(--radius)', padding: '12px 16px', zIndex: 40,
          display: 'flex', flexDirection: 'column', gap: '8px', minWidth: 'min(280px, 90vw)',
          boxShadow: '0 4px 20px rgba(0,0,0,0.5)',
        }}>
          <div style={{ fontSize: '0.9rem', fontWeight: 600 }}>
            Choose targets for {pendingCast.cardName}
          </div>
          <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>
            {targetCountHint(selected.length, fewestTargets, targetReqs.length)} Press Esc to cancel.
          </div>
          {xLimitsTargets && (
            <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>{xTargetHint(choices.x)}</div>
          )}
          {relationHint && (
            <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>{relationHint}</div>
          )}
          {awaitingTargets && (
            <>
              {pendingCast.targetCostNote && (
                <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>{pendingCast.targetCostNote}</div>
              )}
              <div role="status" style={{ display: 'flex', alignItems: 'center', gap: '6px', fontSize: '0.8rem' }}>
                <span>{TARGET_COST_LABEL}</span>
                <ManaCost symbols={displayCost(costForTargets(listedCost, targetCosts, selected))} size={16} />
              </div>
            </>
          )}
          {candidates.length > 0 && (
            <div role="group" aria-label="Legal targets" style={{ display: 'flex', gap: '4px', flexWrap: 'wrap' }}>
              {candidates.map((target, index) => (
                <WithShortcut key={'player' in target ? `p-${target.player.playerId}` : `o-${target.object.objectId}`} shortcut={shortcutFor(index)}>
                <Button
                  variant="secondary"
                  onClick={() => addTarget(target)}
                  disabled={isTargetSelected(selected, target)}
                  aria-label={`Target ${labelOf(target)}`}
                  {...shortcutProps(index)}
                  {...(index === firstOpen ? AUTOFOCUS : {})}
                  style={{ fontSize: '0.75rem', padding: '4px 10px' }}
                >
                  {labelOf(target)}
                </Button>
                </WithShortcut>
              ))}
            </div>
          )}
          {selected.length > 0 && (
            <div role="group" aria-label="Chosen targets" style={{ display: 'flex', gap: '4px', flexWrap: 'wrap' }}>
              {selected.map((target, index) => (
                <button
                  key={index}
                  type="button"
                  onClick={() => removeTarget(target)}
                  aria-label={`Remove target ${labelOf(target)}`}
                  title="Remove this target"
                  style={{
                    fontSize: '0.75rem', background: 'var(--color-bg-secondary)', color: 'var(--color-text)',
                    borderRadius: '4px', padding: '2px 6px', border: '1px solid var(--color-border)', cursor: 'pointer',
                  }}
                >
                  {labelOf(target)} <span aria-hidden="true">✕</span>
                </button>
              ))}
            </div>
          )}
          <div style={{ display: 'flex', gap: '6px', justifyContent: 'flex-end' }}>
            <Button variant="secondary" onClick={handleCancel} style={{ fontSize: '0.8rem', padding: '6px 12px' }}>
              Cancel
            </Button>
            <Button
              variant="primary"
              disabled={!enoughChosen}
              onClick={() => (awaitingTargets ? confirmTargets(selected) : doSubmit(selected))}
              {...(confirmFocused ? AUTOFOCUS : {})}
              style={{ fontSize: '0.8rem', padding: '6px 12px' }}
            >
              {awaitingTargets ? CONFIRM_TARGETS_LABEL : verb}
            </Button>
          </div>
        </div>
      </CastingFrame>
    );
  }

  const costConditions = (alternative ? [alternative] : otherCosts)
    .flatMap((cost) => alternativeCostCondition(cost.castWay) ?? []);

  return (
    <CastingFrame label={heading} stage={`${CastStage.PAY}-${alternative?.castWay ?? CastWay.NORMAL}`}>
      <div className="casting-panel" style={{
        position: 'absolute', bottom: OVERLAY_BOTTOM, left: '50%', transform: 'translateX(-50%)',
        background: 'var(--color-surface)', border: '1px solid var(--color-border)',
        borderRadius: 'var(--radius)', padding: '12px 16px', zIndex: 40,
        display: 'flex', flexDirection: 'column', gap: '8px', minWidth: 'min(260px, 90vw)',
        boxShadow: '0 4px 20px rgba(0,0,0,0.5)',
      }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', fontSize: '0.9rem', fontWeight: 600 }}>
          <span>{heading}</span>
          <ManaCost symbols={displayCost(manaCost)} size={18} />
        </div>
        {announcement && (
          <div style={{ fontSize: '0.8rem' }}>{announcement}</div>
        )}
        {skippedOptional && (
          <div style={{ fontSize: '0.75rem', color: 'var(--color-text-muted)' }}>
            {skippedOptional}: {NOT_ENOUGH_MANA_HINT}
          </div>
        )}
        {costConditions.map((condition) => (
          <div key={condition} style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>{condition}</div>
        ))}
        {autoTapLands && !canCast && (
          <div role="status" style={{ fontSize: '0.8rem', color: 'var(--color-danger-text, var(--color-danger))' }}>
            {AUTO_TAP_BLOCKED_MESSAGE}
          </div>
        )}
        <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>
          {payHint(bestowCostUnknown, manaCost, paysWithConvoke, canPay, needsTargets && !costTargets ? TARGETS_NEXT_STEP : CONFIRM_NEXT_STEP)} Press Esc to cancel.
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: '6px' }}>
          <span style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>Pool:</span>
          <ManaPoolDisplay pool={pool} compact />
        </div>
        <div style={{ display: 'flex', gap: '6px', justifyContent: 'flex-end', flexWrap: 'wrap' }}>
          <Button variant="secondary" onClick={handleCancel} style={{ fontSize: '0.8rem', padding: '6px 12px' }}>
            Cancel
          </Button>
          {!alternative && otherCosts.map((cost, index) => (
            <Button
              key={cost.castWay}
              variant="secondary"
              title={alternativeCostCondition(cost.castWay)}
              onClick={() => setAlternativeChoice({ cast: pendingCast, cost })}
              {...(index === 0 && !canCast && !autoPayFound ? AUTOFOCUS : {})}
              style={{ fontSize: '0.8rem', padding: '6px 12px', display: 'inline-flex', alignItems: 'center', gap: '4px' }}
            >
              {ALTERNATIVE_COST_LABELS[cost.castWay]}
              {cost.manaCost.length > 0 && <ManaCost symbols={displayCost(cost.manaCost)} size={14} />}
            </Button>
          ))}
          {!canPay && !autoTapLands && autoPayFound && (
            <Button
              variant="secondary"
              onClick={() => setAutoPayCast(pendingCast)}
              title="Tap your lands for this cost"
              {...AUTOFOCUS}
              style={{ fontSize: '0.8rem', padding: '6px 12px' }}
            >
              Pay automatically
            </Button>
          )}
          <Button
            variant="primary"
            disabled={!canCast}
            title={canCast ? undefined : 'Tap lands until the pool and convoke cover the mana cost.'}
            onClick={proceedAfterMana}
            {...(canCast ? AUTOFOCUS : {})}
            style={{ fontSize: '0.8rem', padding: '6px 12px' }}
          >
            {needsTargets && !costTargets ? 'Choose Targets' : verb}
          </Button>
        </div>
      </div>
    </CastingFrame>
  );
}
