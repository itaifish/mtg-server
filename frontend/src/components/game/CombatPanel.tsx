import { useState, useCallback, useMemo, useEffect } from 'react';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { useGameActions } from '@/hooks/useGameActions';
import { LegalActionType } from '@/types/enums';
import { Button, WithShortcut } from '@/components/shared';
import { shortcutFor, shortcutProps } from '@/hooks/useNumberShortcuts';
import { ConfirmDialog } from './ConfirmDialog';
import { declarableAttackers } from '@/utils/declarableAttackers';
import { blockableAttackers, minimumBlockersFor, shortBlocks } from '@/utils/blockOptions';
import { combatKeywordWords } from '@/utils/combatKeywords';
import { attackTargetChoices } from '@/utils/attackTargetChoices';
import type { PermanentInfo } from '@/types/api';
import type { AttackerEntry, BlockerEntry } from '@/types/models';

const ONE_ATTACK_TARGET = 1;

const SELECTED_MARK = '✓';
const NO_BLOCKABLE_ATTACKER = 'cannot block any attacker';
const ONE_BLOCKER = 1;

function needsBlockersText(minimumBlockers: number): string {
  return `needs ${minimumBlockers} blockers`;
}

/** What a defender needs to know about an attacker before blocking it, as "menace, needs 2 blockers". */
function attackerNotes(combatKeywords: readonly string[], minimumBlockers: number): string {
  const needs = minimumBlockers > ONE_BLOCKER ? [needsBlockersText(minimumBlockers)] : [];
  return [...combatKeywords, ...needs].join(', ');
}

function shortBlockText(name: string, blockerCount: number, minimumBlockers: number): string {
  return `${name} can be blocked only by ${minimumBlockers} or more creatures. Add ${minimumBlockers - blockerCount} more or remove the block.`;
}

interface CombatPanelProps {
  /** How many numbered buttons the Actions list shows before this panel. */
  shortcutOffset?: number;
}

export function CombatPanel({ shortcutOffset = 0 }: CombatPanelProps = {}) {
  const legalActions = useGameStore((s) => s.legalActions);
  const gameState = useGameStore((s) => s.gameState);
  const playerId = useLobbyStore((s) => s.playerId) ?? '';
  const players = gameState?.players;
  const opponents = useMemo(() => players?.filter((p) => p.playerId !== playerId) ?? [], [players, playerId]);
  const { declareAttackers, declareBlockers, isLoading } = useGameActions();

  const declaredAttackerIds = useUiStore((s) => s.declaredAttackerIds);
  const setCombatSelection = useUiStore((s) => s.setCombatSelection);
  const clearDeclaredAttackers = useUiStore((s) => s.clearDeclaredAttackers);
  const toggleDeclaredAttacker = useUiStore((s) => s.toggleDeclaredAttacker);

  const attackAction = legalActions.find((a) => a.actionType === LegalActionType.DECLARE_ATTACKERS);
  const listedAttackers = attackAction?.attackers;
  const attackTargets = attackAction?.attackTargets;
  const isAttacking = attackAction !== undefined;
  const [attackTargetKeys, setAttackTargetKeys] = useState<Record<number, string>>({});
  const blockAction = legalActions.find((a) => a.actionType === LegalActionType.DECLARE_BLOCKERS);
  const isBlocking = blockAction !== undefined;
  const blockOptions = blockAction?.blockOptions;

  const [blockers, setBlockers] = useState<BlockerEntry[]>([]);
  const [confirmingAttack, setConfirmingAttack] = useState(false);

  const eligibleAttackers = useMemo(
    () => declarableAttackers(gameState?.battlefield ?? [], playerId, listedAttackers),
    [gameState?.battlefield, playerId, listedAttackers],
  );

  // Sync combat mode + eligible attacker IDs to uiStore so Card3D can handle clicks/highlights.
  // This is idempotent and does NOT clear the player's current selection (important across polls).
  useEffect(() => {
    if (isAttacking) {
      setCombatSelection('attackers', new Set(eligibleAttackers.map((p) => p.objectId)));
    }
  }, [isAttacking, eligibleAttackers, setCombatSelection]);

  // Clear declared attackers only when leaving the declare-attackers step entirely.
  useEffect(() => {
    if (!isAttacking) {
      clearDeclaredAttackers();
    }
  }, [isAttacking, clearDeclaredAttackers]);

  // Eligible blockers: our untapped creatures
  const eligibleBlockers = useMemo(() =>
    (gameState?.battlefield ?? []).filter((p) =>
      p.controller === playerId &&
      p.cardTypes.some((t) => t.toLowerCase() === 'creature') &&
      !p.tapped
    ), [gameState?.battlefield, playerId]);

  // Attacking creatures (from combat info), resolved with names from battlefield
  const attackingCreatures = useMemo(() => {
    const combatAttackers = gameState?.combat?.attackers ?? [];
    const bf = gameState?.battlefield ?? [];
    return combatAttackers.map((atk) => {
      const perm = bf.find((p) => p.objectId === atk.objectId);
      const stats = perm ? ` ${perm.effectivePower ?? perm.power}/${perm.effectiveToughness ?? perm.toughness}` : '';
      return {
        ...atk,
        name: perm?.name ?? `Creature #${atk.objectId}`,
        stats,
        combatKeywords: combatKeywordWords(perm?.keywords),
        keywords: perm?.keywords ?? [],
      };
    });
  }, [gameState?.combat, gameState?.battlefield]);

  const blockRows = useMemo(() => {
    let position = shortcutOffset;
    return eligibleBlockers.map((blocker) => ({
      blocker,
      choices: blockableAttackers(blocker, attackingCreatures, blockOptions)
        .map((attacker) => ({ attacker, minimumBlockers: minimumBlockersFor(attacker.objectId, blockOptions), position: position++ })),
    }));
  }, [eligibleBlockers, attackingCreatures, blockOptions, shortcutOffset]);
  const offeredBlocks = useMemo(
    () => blockers.filter((block) =>
      blockRows.some((row) => row.blocker.objectId === block.objectId && row.choices.some((choice) => choice.attacker.objectId === block.blockingId))),
    [blockers, blockRows],
  );
  const shortBlockMessages = useMemo(
    () => shortBlocks(offeredBlocks, blockOptions).map(({ attackerId, blockerCount, minimumBlockers }) => {
      const name = attackingCreatures.find((attacker) => attacker.objectId === attackerId)?.name ?? `Creature #${attackerId}`;
      return shortBlockText(name, blockerCount, minimumBlockers);
    }),
    [offeredBlocks, blockOptions, attackingCreatures],
  );
  const confirmBlockersPosition = shortcutOffset + blockRows.reduce((total, row) => total + row.choices.length, 0);

  const toggleBlocker = useCallback(
    (objectId: number, blockingId: number) => {
      setBlockers((prev) => {
        const others = prev.filter((b) => b.objectId !== objectId);
        const wasBlockingIt = prev.some((b) => b.objectId === objectId && b.blockingId === blockingId);
        return wasBlockingIt ? others : [...others, { objectId, blockingId }];
      });
    },
    [],
  );

  // A creature the player picked can leave the list before the player confirms.
  const declaredIds = useMemo(() => {
    const eligibleIds = new Set(eligibleAttackers.map((creature) => creature.objectId));
    return Array.from(declaredAttackerIds).filter((objectId) => eligibleIds.has(objectId));
  }, [declaredAttackerIds, eligibleAttackers]);

  // CR 508.1b: each attacker attacks a player or a planeswalker that player controls.
  const attackChoices = useMemo(
    () => attackTargetChoices(attackTargets, players ?? [], gameState?.battlefield ?? []),
    [attackTargets, players, gameState?.battlefield],
  );
  const choosesAttackTarget = attackChoices.length > ONE_ATTACK_TARGET;
  const attackChoiceOf = useCallback(
    (objectId: number) => attackChoices.find((choice) => choice.key === attackTargetKeys[objectId]) ?? attackChoices[0],
    [attackChoices, attackTargetKeys],
  );

  const confirmAttackers = useCallback(() => {
    const defaultTarget = opponents[0]?.playerId ?? '';
    const entries: AttackerEntry[] = declaredIds.map((objectId) => {
      const target = attackChoiceOf(objectId)?.target;
      return {
        objectId,
        targetPlayerId: target?.playerId ?? defaultTarget,
        ...(target?.planeswalkerId != null ? { targetPlaneswalkerId: target.planeswalkerId } : {}),
      };
    });
    declareAttackers(entries);
    clearDeclaredAttackers();
    setAttackTargetKeys({});
    setConfirmingAttack(false);
  }, [opponents, declaredIds, attackChoiceOf, declareAttackers, clearDeclaredAttackers]);

  const declaredCreatures = eligibleAttackers.filter((creature) => declaredIds.includes(creature.objectId));
  const statsOf = (creature: PermanentInfo) =>
    `${creature.name} (${creature.effectivePower ?? creature.power}/${creature.effectiveToughness ?? creature.toughness})`;
  const opponentNames = opponents.map((opponent) => opponent.name).join(', ') || 'the opponent';
  // CR 508.1b: with more than one thing to attack, the question says what each attacker attacks.
  const attackQuestion = choosesAttackTarget
    ? declaredCreatures
      .map((creature) => `${statsOf(creature)} attacks ${attackChoiceOf(creature.objectId)?.label ?? opponentNames}.`)
      .join(' ')
    : `Attack with ${declaredCreatures.map(statsOf).join(', ')} against ${opponentNames}.`;

  if (!isAttacking && !isBlocking) return null;

  return (
    <div
      role="region"
      aria-label={isAttacking ? 'Declare attackers' : 'Declare blockers'}
      style={{ padding: '16px', background: 'var(--color-surface)', borderRadius: 'var(--radius)' }}
    >
      <h2 style={{ margin: '0 0 12px', fontSize: '1rem' }}>
        {isAttacking ? 'Declare Attackers' : 'Declare Blockers'}
      </h2>

      {isAttacking && (
        <>
          <p style={{ color: 'var(--color-text-muted)', margin: '0 0 8px', fontSize: '0.85rem' }}>
            {eligibleAttackers.length === 0
              ? 'No eligible attackers.'
              : `Pick the creatures that attack${opponents.length > 0 ? ` ${opponents.map((o) => o.name).join(', ')}` : ''}, here or by clicking them on the table. Confirm with none to skip combat.`}
          </p>
          {eligibleAttackers.length > 0 && (
            <div style={{ display: 'flex', gap: '6px', flexWrap: 'wrap', marginBottom: '8px' }}>
              {eligibleAttackers.map((creature, index) => {
                const attacking = declaredIds.includes(creature.objectId);
                return (
                  <WithShortcut key={creature.objectId} shortcut={shortcutFor(shortcutOffset + index)}>
                  <Button
                    variant={attacking ? 'primary' : 'secondary'}
                    aria-pressed={attacking}
                    onClick={() => toggleDeclaredAttacker(creature.objectId)}
                    {...shortcutProps(shortcutOffset + index)}
                    style={{ fontSize: '0.8rem', padding: '4px 10px' }}
                  >
                    {attacking && <span aria-hidden="true">{SELECTED_MARK}</span>}
                    <span>{creature.name} {creature.effectivePower ?? creature.power}/{creature.effectiveToughness ?? creature.toughness}</span>
                  </Button>
                  </WithShortcut>
                );
              })}
            </div>
          )}
          {choosesAttackTarget && declaredCreatures.map((creature) => (
            <label key={creature.objectId} style={{ display: 'flex', gap: '6px', alignItems: 'center', marginBottom: '6px', fontSize: '0.8rem' }}>
              <span>{creature.name} attacks</span>
              <select
                aria-label={`${creature.name} attacks`}
                value={attackChoiceOf(creature.objectId)?.key ?? ''}
                onChange={(event) => setAttackTargetKeys((current) => ({ ...current, [creature.objectId]: event.target.value }))}
                style={{ minHeight: '24px' }}
              >
                {attackChoices.map((choice) => <option key={choice.key} value={choice.key}>{choice.label}</option>)}
              </select>
            </label>
          ))}
          <WithShortcut shortcut={shortcutFor(shortcutOffset + eligibleAttackers.length)}>
            <Button
              variant="primary"
              disabled={isLoading}
              loading={isLoading}
              onClick={() => (declaredIds.length === 0 ? confirmAttackers() : setConfirmingAttack(true))}
              {...shortcutProps(shortcutOffset + eligibleAttackers.length)}
            >
              Confirm Attackers ({declaredIds.length})
            </Button>
          </WithShortcut>
        </>
      )}

      {confirmingAttack && (
        <ConfirmDialog
          title="Declare attackers?"
          message={`${attackQuestion} This cannot be undone.`}
          confirmLabel="Declare Attackers"
          onConfirm={confirmAttackers}
          onCancel={() => setConfirmingAttack(false)}
        />
      )}

      {isBlocking && (
        <>
          <p style={{ color: 'var(--color-text-muted)', margin: '0 0 8px', fontSize: '0.85rem' }}>
            Assign blockers to attacking creatures.
          </p>
          {blockRows.map(({ blocker, choices }) => {
            const existing = blockers.find((b) => b.objectId === blocker.objectId);
            return (
              <div key={blocker.objectId} role="group" aria-label={`${blocker.name} blocks`} style={{ marginBottom: '6px', fontSize: '0.8rem' }}>
                <span style={{ fontWeight: 600 }}>{blocker.name} {blocker.effectivePower ?? blocker.power}/{blocker.effectiveToughness ?? blocker.toughness}</span>
                {choices.length === 0 ? (
                  <span style={{ color: 'var(--color-text-muted)', margin: '0 6px' }}>{NO_BLOCKABLE_ATTACKER}</span>
                ) : (
                  <span aria-hidden="true" style={{ color: 'var(--color-text-muted)', margin: '0 6px' }}>blocks →</span>
                )}
                {choices.map(({ attacker: atk, minimumBlockers, position }) => {
                  const blocking = existing?.blockingId === atk.objectId;
                  return (
                    <WithShortcut key={atk.objectId} shortcut={shortcutFor(position)}>
                    <Button
                      variant={blocking ? 'primary' : 'secondary'}
                      aria-pressed={blocking}
                      onClick={() => toggleBlocker(blocker.objectId, atk.objectId)}
                      {...shortcutProps(position)}
                      style={{ fontSize: '0.75rem', padding: '2px 8px', marginRight: '4px' }}
                    >
                      {blocking && <span aria-hidden="true">{SELECTED_MARK}</span>}
                      <span className="sr-only">{blocker.name} blocks </span>
                      <span>{atk.name}</span>{atk.stats && <span>{atk.stats}</span>}
                      {attackerNotes(atk.combatKeywords, minimumBlockers) && <span> ({attackerNotes(atk.combatKeywords, minimumBlockers)})</span>}
                    </Button>
                    </WithShortcut>
                  );
                })}
              </div>
            );
          })}
          {eligibleBlockers.length === 0 && (
            <span style={{ color: 'var(--color-text-muted)', fontSize: '0.8rem' }}>No eligible blockers</span>
          )}
          {shortBlockMessages.map((message) => (
            <p key={message} role="alert" style={{ color: 'var(--color-danger-text, var(--color-danger))', margin: '6px 0 0', fontSize: '0.8rem' }}>
              {message}
            </p>
          ))}
          <div style={{ marginTop: '8px' }}>
            <WithShortcut shortcut={shortcutFor(confirmBlockersPosition)}>
              <Button
                variant="primary"
                disabled={isLoading || shortBlockMessages.length > 0}
                loading={isLoading}
                onClick={() => { declareBlockers(offeredBlocks); setBlockers([]); }}
                {...shortcutProps(confirmBlockersPosition)}
              >
                Confirm Blockers ({offeredBlocks.length})
              </Button>
            </WithShortcut>
          </div>
        </>
      )}
    </div>
  );
}
