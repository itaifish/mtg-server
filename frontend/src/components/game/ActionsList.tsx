import { useCallback, useMemo, useRef } from 'react';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { useGameActions } from '@/hooks/useGameActions';
import { hasOpenDialog, shortcutFor, shortcutProps, useNumberShortcuts } from '@/hooks/useNumberShortcuts';
import { FOCUS_HOME_ATTRIBUTE } from '@/hooks/useOverlayFocus';
import { LegalActionType } from '@/types/enums';
import { abilityLabel } from '@/utils/abilityLabel';
import { displayCost } from '@/utils/displayCost';
import { WithShortcut } from '@/components/shared';
import { CombatPanel } from './CombatPanel';
import { ManaCost } from './ManaCost';
import { NOT_ENOUGH_MANA, optionCost, playOptions, targetCostNote } from './playOptions';
import type { PlayKind, PlayOption } from './playOptions';
import { usePlayPurposes } from './usePlayPurposes';
import { useCardOracles } from './useCardOracles';
import { landFaceName } from './landFace';

const GROUPS: readonly { kind: PlayKind; title: string }[] = [
  { kind: LegalActionType.PLAY_LAND, title: 'Lands' },
  { kind: LegalActionType.CAST_SPELL, title: 'Spells' },
  { kind: LegalActionType.ACTIVATE_ABILITY, title: 'Abilities' },
];
const COMBAT_TITLE = 'Combat';
// WCAG 1.4.3: a play the player cannot pay for is still a button that works, so its text keeps 4.5:1.
const UNAFFORDABLE_OPACITY = 0.75;
const DISABLED_OPACITY = 0.55;
const NOTHING_TO_PLAY = 'No lands, spells or abilities to play right now.';
const LAND_CARD_TYPE = 'land';
const PLAY_VERB = 'Play';

const COMBAT_ACTIONS: ReadonlySet<LegalActionType> = new Set([
  LegalActionType.DECLARE_ATTACKERS,
  LegalActionType.DECLARE_BLOCKERS,
]);

const groupTitleStyle: React.CSSProperties = {
  fontSize: '0.7rem', fontWeight: 700, textTransform: 'uppercase', letterSpacing: '0.05em',
  color: 'var(--color-text-muted)', minWidth: '4.5em',
};

/**
 * Every play the player can make now as a button: lands, spells, abilities,
 * and the combat declaration. The buttons work with Tab and Enter, and the
 * number keys 1 to 9 press them in the order shown.
 */
export function ActionsList() {
  const gameState = useGameStore((s) => s.gameState);
  const legalActions = useGameStore((s) => s.legalActions);
  const isSubmitting = useGameStore((s) => s.isSubmitting);
  const playerId = useLobbyStore((s) => s.playerId);
  const pendingCast = useUiStore((s) => s.pendingCast);
  const startCasting = useUiStore((s) => s.startCasting);
  const { playLand } = useGameActions();
  const { purposeOf } = usePlayPurposes();
  const sectionRef = useRef<HTMLElement>(null);

  const { groups, optionCount } = useMemo(() => {
    const options = gameState && playerId ? playOptions(gameState, legalActions, playerId, purposeOf) : [];
    let shown = 0;
    const filled = GROUPS
      .map((group) => ({ ...group, options: options.filter((option) => option.kind === group.kind) }))
      .filter((group) => group.options.length > 0)
      .map((group) => {
        const first = shown;
        shown += group.options.length;
        return { ...group, first };
      });
    return { groups: filled, optionCount: shown };
  }, [gameState, legalActions, playerId, purposeOf]);
  const hasCombat = legalActions.some((action) => COMBAT_ACTIONS.has(action.actionType));
  const doubleFacedLandNames = useMemo(() => [...new Set(groups
    .flatMap((group) => group.options)
    .filter((option) => option.kind === LegalActionType.PLAY_LAND && option.card && option.card.cardType !== LAND_CARD_TYPE)
    .map((option) => option.card!.name))].sort(), [groups]);
  const oracles = useCardOracles(doubleFacedLandNames);
  const landFaceOf = (option: PlayOption): string | undefined =>
    option.kind === LegalActionType.PLAY_LAND && option.card ? landFaceName(option.card.name, oracles.get(option.card.name)?.faces) : undefined;

  const choose = (option: PlayOption) => {
    const { action, card } = option;
    const objectId = action.objectId!;
    if (option.kind === LegalActionType.PLAY_LAND) {
      void playLand(objectId);
      return;
    }
    startCasting({
      objectId,
      cardName: card?.name ?? option.label,
      manaValue: card?.manaValue ?? 0,
      manaCost: optionCost(option),
      targetRequirements: action.targetRequirements,
      fewestTargets: action.fewestTargets,
      ...(option.kind === LegalActionType.ACTIVATE_ABILITY
        ? { abilityIndex: action.abilityIndex ?? 0, abilityDescription: action.description ? abilityLabel(action.description) : undefined, abilityCosts: action.costs }
        : { targetCosts: action.targetCosts, targetCostNote: action.description, bestowTarget: action.bestowTarget }),
    });
  };

  const canChoose = !pendingCast && !isSubmitting;
  const shortcutsBlocked = useCallback(() => hasOpenDialog() || useUiStore.getState().pendingCast !== null, []);
  useNumberShortcuts(sectionRef, shortcutsBlocked);

  return (
    <section
      ref={sectionRef}
      aria-label="Actions"
      tabIndex={-1}
      {...{ [FOCUS_HOME_ATTRIBUTE]: '' }}
      className="actions-list"
      style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}
    >
      {optionCount === 0 && !hasCombat && (
        <p style={{ margin: 0, fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>{NOTHING_TO_PLAY}</p>
      )}
      {groups.map((group) => (
        <div key={group.kind} role="group" aria-label={group.title} style={{ display: 'flex', gap: '6px', flexWrap: 'wrap', alignItems: 'center' }}>
          <span aria-hidden="true" style={groupTitleStyle}>{group.title}</span>
          {group.options.map((option, offset) => {
            const index = group.first + offset;
            const shortcut = shortcutFor(index);
            const cost = optionCost(option);
            const landFace = landFaceOf(option);
            return (
              <WithShortcut key={`${option.kind}-${option.action.objectId}-${option.action.abilityIndex ?? 0}`} shortcut={shortcut}>
              <button
                type="button"
                className="play-option"
                disabled={!canChoose}
                onClick={() => choose(option)}
                {...shortcutProps(index)}
                title={[shortcut ? `Shortcut: ${shortcut}` : '', option.affordable ? '' : NOT_ENOUGH_MANA, targetCostNote(option)].filter(Boolean).join('. ')}
                style={{
                  opacity: canChoose ? (option.affordable ? 1 : UNAFFORDABLE_OPACITY) : DISABLED_OPACITY,
                  borderStyle: option.affordable ? 'solid' : 'dashed',
                  display: 'inline-flex', alignItems: 'center', gap: '6px', minHeight: '36px',
                  padding: '6px 12px', borderRadius: 'var(--radius)', cursor: canChoose ? 'pointer' : 'not-allowed',
                  borderWidth: '2px', borderColor: 'var(--color-gold)', background: 'var(--color-bg-secondary)', color: 'var(--color-text)',
                  fontSize: '0.85rem',
                }}
              >
                <span>{landFace ? `${PLAY_VERB} ${landFace}` : option.label}{option.copies > 1 ? ` (x${option.copies})` : ''}</span>
                {landFace && <span style={{ fontSize: '0.7rem', color: 'var(--color-text-muted)' }}>(land side of {option.card!.name})</span>}
                {cost.length > 0 && <ManaCost symbols={displayCost(cost)} size={14} />}
                {!option.affordable && <span style={{ fontSize: '0.7rem' }}>(needs more mana)</span>}
              </button>
              </WithShortcut>
            );
          })}
        </div>
      ))}
      {hasCombat && (
        <div role="group" aria-label={COMBAT_TITLE}>
          <CombatPanel shortcutOffset={optionCount} />
        </div>
      )}
    </section>
  );
}
