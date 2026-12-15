import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useUiStore } from '@/stores/uiStore';
import type { PendingCast } from '@/stores/uiStore';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useGameActions } from '@/hooks/useGameActions';
import { LegalActionType } from '@/types/enums';
import { ManaPoolDisplay, EMPTY_POOL } from './ManaPoolDisplay';
import { ManaCost } from './ManaCost';
import { Button } from '@/components/shared';
import {
  buildManaPayment,
  canPayManaCost,
  lifeCost,
  maxX,
  nextManaAbilityToTap,
  phyrexianSymbolCount,
  PHYREXIAN_LIFE,
  poolWithSources,
  xSymbolCount,
} from '@/utils/manaPayment';
import type { CastChoices } from '@/utils/manaPayment';
import { CastChoicesPanel } from './CastChoicesPanel';
import { hasRestrictedMana, spendPurposeFor } from './castPurpose';
import { useCardOracle } from './useCardOracle';
import { isTargetSelected, targetLabel } from './targeting';
import { targetCandidates } from './targetCandidates';
import type { SpellTarget } from '@/types/actions';
import type { PendingDecisionInfo } from '@/types/api';
import type { LegalAction } from '@/types/models';

const AUTO_TAP_BLOCKED_MESSAGE =
  'Auto-tap cannot cover this cost. Tap lands yourself or cancel.';

function abilityKey(ability: LegalAction): string {
  return `${ability.objectId}:${ability.abilityIndex ?? 0}`;
}

function asksForNumber(pending: PendingDecisionInfo | undefined, playerId: string | null): boolean {
  return pending !== undefined && pending.playerId === playerId && 'chooseNumber' in pending.decision;
}

/** What the caster announced for one pending cast. */
interface AnnouncedChoices {
  cast: PendingCast;
  x: number;
  phyrexianLife: number;
  confirmed: boolean;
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
  const legalActions = useGameStore((s) => s.legalActions);
  const gameState = useGameStore((s) => s.gameState);
  const playerId = useLobbyStore((s) => s.playerId);
  const { castSpell, activateAbility, activateManaAbility, isLoading } = useGameActions();
  const attemptedManaAbilities = useRef(new WeakMap<PendingCast, Set<string>>());
  const [announced, setAnnounced] = useState<AnnouncedChoices | null>(null);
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

  const manaAbilities = useMemo(
    () => legalActions.filter(
      (action) => action.actionType === LegalActionType.ACTIVATE_MANA_ABILITY && action.objectId != null,
    ),
    [legalActions],
  );
  const player = gameState?.players.find((candidate) => candidate.playerId === playerId);
  const pool = player?.manaPool ?? EMPTY_POOL;
  const manaCost = useMemo(() => pendingCast?.manaCost ?? [], [pendingCast]);
  const targetReqs = useMemo(() => pendingCast?.targetRequirements ?? [], [pendingCast]);
  const needsTargets = targetReqs.length > 0;

  const card = gameState?.hand?.find((candidate) => candidate.objectId === pendingCast?.objectId);
  const restrictedManaInPlay = hasRestrictedMana(pool)
    || manaAbilities.some((ability) => hasRestrictedMana(ability.manaProduced));
  const { data: oracle } = useCardOracle(restrictedManaInPlay ? card?.oracleId : undefined);
  const purpose = useMemo(() => spendPurposeFor(card, oracle), [card, oracle]);

  const current = pendingCast && announced?.cast === pendingCast ? announced : null;
  const xCount = xSymbolCount(manaCost);
  const phyrexianCount = phyrexianSymbolCount(manaCost);
  const needsChoices = xCount > 0 || phyrexianCount > 0;
  const choicesMade = !needsChoices || (current?.confirmed ?? false);
  const lifeTotal = player?.lifeTotal;
  const choices: CastChoices = useMemo(() => ({
    x: current?.x ?? 0,
    phyrexianLife: current?.phyrexianLife ?? 0,
    purpose,
    lifeTotal,
  }), [current, purpose, lifeTotal]);
  const canPay = canPayManaCost(manaCost, pool, choices);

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
    const payment = pendingCast.manaCost ? buildManaPayment(pendingCast.manaCost, pool, choices) : [];
    const x = xSymbolCount(pendingCast.manaCost ?? []) > 0 ? choices.x : undefined;
    const { setAnnouncedX } = useUiStore.getState();
    setSubmitting(true);
    try {
      if (pendingCast.abilityIndex !== undefined) {
        // An ability carries no X field, so the server may still ask for X with a ChooseNumber.
        setAnnouncedX(x ?? null);
        await activateAbility(pendingCast.objectId, pendingCast.abilityIndex, payment, targets);
      } else {
        setAnnouncedX(null);
        await castSpell(pendingCast.objectId, payment, targets, x);
      }
    } finally {
      setSubmitting(false);
    }
    if (!asksForNumber(useGameStore.getState().gameState?.pendingDecision, playerId)) setAnnouncedX(null);
    exitTargetingMode();
    cancelCasting();
  }, [pendingCast, pool, choices, castSpell, activateAbility, exitTargetingMode, cancelCasting, playerId]);

  const proceedAfterMana = useCallback(() => {
    if (needsTargets) {
      enterTargetingMode({
        actionType: LegalActionType.CAST_SPELL,
        requiredTargets: targetReqs.length,
      });
    } else {
      void doSubmit();
    }
  }, [needsTargets, targetReqs.length, enterTargetingMode, doSubmit]);

  const tap = useCallback(async (objectId: number, abilityIndex: number, seenActionCount: number) => {
    lastTapActionCount.current = seenActionCount;
    setSubmitting(true);
    try {
      await activateManaAbility(objectId, abilityIndex);
    } finally {
      // A tap the server refused leaves the action count unchanged. The next source may then be tried.
      if (useGameStore.getState().gameState?.actionCount === seenActionCount) lastTapActionCount.current = null;
      setSubmitting(false);
    }
  }, [activateManaAbility]);

  useEffect(() => {
    if (!pendingCast || !autoTapLands || targetingMode || !choicesMade || isLoading || submitting) return;

    if (canPay) {
      proceedAfterMana();
      return;
    }

    // A poll can rerun this effect before a tap's result arrives. Tap at most once per game action.
    if (actionCount === undefined || lastTapActionCount.current === actionCount) return;
    const attempted = attemptedFor(pendingCast);
    const remaining = manaAbilities.filter((ability) => !attempted.has(abilityKey(ability)));
    const next = nextManaAbilityToTap(manaCost, pool, remaining, choices);
    if (next?.objectId != null) {
      attempted.add(abilityKey(next));
      void tap(next.objectId, next.abilityIndex ?? 0, actionCount);
    }
  }, [
    pendingCast,
    autoTapLands,
    targetingMode,
    choicesMade,
    isLoading,
    submitting,
    canPay,
    actionCount,
    manaCost,
    pool,
    choices,
    manaAbilities,
    tap,
    proceedAfterMana,
    attemptedFor,
  ]);

  const handleCancel = () => {
    exitTargetingMode();
    cancelCasting();
  };

  if (!pendingCast) return null;

  const isAbility = pendingCast.abilityIndex !== undefined;
  const verb = isAbility ? 'Activate' : 'Cast';
  const heading = isAbility
    ? `Activating ${pendingCast.cardName}${pendingCast.abilityDescription ? `: ${pendingCast.abilityDescription}` : ''}`
    : `Casting: ${pendingCast.cardName}`;

  if (!choicesMade) {
    const reachable = poolWithSources(pool, manaAbilities, purpose);
    const lifeSymbols = choices.phyrexianLife;
    const affordableLifeSymbols = lifeTotal === undefined
      ? phyrexianCount
      : Math.min(phyrexianCount, Math.floor(lifeTotal / PHYREXIAN_LIFE));
    return (
      <CastChoicesPanel
        cardName={pendingCast.cardName}
        manaCost={pendingCast.manaCost}
        x={xCount > 0 ? { value: choices.x, max: maxX(manaCost, reachable, choices) } : undefined}
        phyrexianLife={phyrexianCount > 0
          ? { value: lifeSymbols, max: affordableLifeSymbols, total: phyrexianCount }
          : undefined}
        onXChange={(x) => updateAnnounced({ x })}
        onPhyrexianLifeChange={(phyrexianLife) => updateAnnounced({ phyrexianLife })}
        onContinue={() => updateAnnounced({ confirmed: true })}
        onCancel={handleCancel}
      />
    );
  }

  const announcement = [
    xCount > 0 ? `X = ${choices.x}` : undefined,
    phyrexianCount > 0 ? `Life cost: ${lifeCost(manaCost, choices)}` : undefined,
  ].filter(Boolean).join(', ');

  const attempted = attemptedFor(pendingCast);
  const untried = manaAbilities.filter((ability) => !attempted.has(abilityKey(ability)));
  const autoPayFound = nextManaAbilityToTap(manaCost, pool, untried, choices) !== undefined;
  const showAutoTap = autoTapLands && !targetingMode && (isLoading || submitting || canPay || autoPayFound);

  if (showAutoTap) {
    return (
      <div style={{
        position: 'absolute', bottom: '60px', left: '50%', transform: 'translateX(-50%)',
        background: 'var(--color-surface)', border: '1px solid var(--color-border)',
        borderRadius: 'var(--radius)', padding: '12px 16px', zIndex: 40,
        boxShadow: '0 4px 20px rgba(0,0,0,0.5)', fontSize: '0.85rem',
      }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
          <span>Auto-tapping lands for {pendingCast.cardName}</span>
          <ManaCost symbols={pendingCast.manaCost} size={18} />
        </div>
      </div>
    );
  }

  if (targetingMode) {
    const selected = targetingMode.selectedTargets;
    return (
      <div style={{
        position: 'absolute', bottom: '60px', left: '50%', transform: 'translateX(-50%)',
        background: 'var(--color-surface)', border: '1px solid var(--color-gold)',
        borderRadius: 'var(--radius)', padding: '12px 16px', zIndex: 40,
        display: 'flex', flexDirection: 'column', gap: '8px', minWidth: '280px',
        boxShadow: '0 4px 20px rgba(0,0,0,0.5)',
      }}>
        <div style={{ fontSize: '0.9rem', fontWeight: 600 }}>
          Choose targets for {pendingCast.cardName}
        </div>
        <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>
          Pick a target below or click it on the table ({selected.length}/{targetReqs.length}). Press Esc to cancel.
        </div>
        {gameState && selected.length < targetReqs.length && (
          <div style={{ display: 'flex', gap: '4px', flexWrap: 'wrap' }}>
            {targetCandidates(gameState, targetReqs[selected.length].validKinds).map((target) => (
              <Button
                key={'player' in target ? `p-${target.player.playerId}` : `o-${target.object.objectId}`}
                variant="secondary"
                onClick={() => addTarget(target)}
                disabled={isTargetSelected(selected, target)}
                style={{ fontSize: '0.75rem', padding: '4px 10px' }}
              >
                {targetLabel(target, gameState)}
              </Button>
            ))}
          </div>
        )}
        {selected.length > 0 && (
          <div style={{ display: 'flex', gap: '4px', flexWrap: 'wrap' }}>
            {selected.map((target, index) => (
              <span key={index} style={{
                fontSize: '0.75rem', background: 'var(--color-bg-secondary)',
                borderRadius: '4px', padding: '2px 6px', border: '1px solid var(--color-border)',
              }}>
                {targetLabel(target, gameState)}
              </span>
            ))}
          </div>
        )}
        <div style={{ display: 'flex', gap: '6px', justifyContent: 'flex-end' }}>
          <Button variant="secondary" onClick={handleCancel} style={{ fontSize: '0.8rem', padding: '6px 12px' }}>
            Cancel
          </Button>
          <Button
            variant="primary"
            disabled={selected.length < targetReqs.length}
            onClick={() => doSubmit(selected)}
            style={{ fontSize: '0.8rem', padding: '6px 12px' }}
          >
            {verb}
          </Button>
        </div>
      </div>
    );
  }

  return (
    <div style={{
      position: 'absolute', bottom: '60px', left: '50%', transform: 'translateX(-50%)',
      background: 'var(--color-surface)', border: '1px solid var(--color-border)',
      borderRadius: 'var(--radius)', padding: '12px 16px', zIndex: 40,
      display: 'flex', flexDirection: 'column', gap: '8px', minWidth: '260px',
      boxShadow: '0 4px 20px rgba(0,0,0,0.5)',
    }}>
      <div style={{ display: 'flex', alignItems: 'center', gap: '8px', fontSize: '0.9rem', fontWeight: 600 }}>
        <span>{heading}</span>
        <ManaCost symbols={pendingCast.manaCost} size={18} />
      </div>
      {announcement && (
        <div style={{ fontSize: '0.8rem' }}>{announcement}</div>
      )}
      {autoTapLands && !canPay && (
        <div role="status" style={{ fontSize: '0.8rem', color: 'var(--color-danger)' }}>
          {AUTO_TAP_BLOCKED_MESSAGE}
        </div>
      )}
      <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>
        {manaCost.length > 0 ? 'Tap lands to add mana, then confirm.' : 'No mana is needed. Confirm to go ahead.'} Press Esc to cancel.
      </div>
      <div style={{ display: 'flex', alignItems: 'center', gap: '6px' }}>
        <span style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>Pool:</span>
        <ManaPoolDisplay pool={pool} compact />
      </div>
      <div style={{ display: 'flex', gap: '6px', justifyContent: 'flex-end' }}>
        <Button variant="secondary" onClick={handleCancel} style={{ fontSize: '0.8rem', padding: '6px 12px' }}>
          Cancel
        </Button>
        {!canPay && !autoTapLands && autoPayFound && (
          <Button
            variant="secondary"
            onClick={() => setAutoPayCast(pendingCast)}
            title="Tap your lands for this cost"
            style={{ fontSize: '0.8rem', padding: '6px 12px' }}
          >
            Pay automatically
          </Button>
        )}
        <Button
          variant="primary"
          disabled={!canPay}
          title={canPay ? undefined : 'Tap lands until the pool covers the mana cost.'}
          onClick={proceedAfterMana}
          style={{ fontSize: '0.8rem', padding: '6px 12px' }}
        >
          {needsTargets ? 'Choose Targets' : verb}
        </Button>
      </div>
    </div>
  );
}