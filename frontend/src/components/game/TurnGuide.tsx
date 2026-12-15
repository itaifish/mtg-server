import { useEffect, useMemo } from 'react';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { useGameActions } from '@/hooks/useGameActions';
import { LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { mapGameStateToZones } from '@/types/game3d';
import type { CardData } from '@/types/game3d';
import { turnHint } from '@/utils/turnHint';
import { abilityLabel } from '@/utils/abilityLabel';
import { makeAffordabilityCheck } from '@/utils/affordability';
import { EMPTY_POOL } from './ManaPoolDisplay';
import { ManaCost } from './ManaCost';

/** Number keys 1 to 9 pick the matching option. */
const MAX_SHORTCUT_OPTIONS = 9;

const OPTION_ACTIONS: ReadonlySet<LegalActionType> = new Set([
  LegalActionType.PLAY_LAND,
  LegalActionType.CAST_SPELL,
  LegalActionType.ACTIVATE_ABILITY,
]);

const VERBS = {
  [LegalActionType.PLAY_LAND]: 'Play',
  [LegalActionType.CAST_SPELL]: 'Cast',
  [LegalActionType.ACTIVATE_ABILITY]: 'Use',
} as const satisfies Partial<Record<LegalActionType, string>>;

export interface PlayOption {
  action: LegalAction;
  card: CardData | undefined;
  label: string;
  /**
   * False when the mana pool and untapped sources look too small for the
   * cost. The check ignores spending restrictions, so the option stays
   * clickable and only looks dimmed.
   */
  affordable: boolean;
  /** How many identical cards this one button stands for. */
  copies: number;
}

export const NOT_ENOUGH_MANA = 'You may not have enough untapped mana for this yet.';

function cardsById(state: GetGameStateResponse): Map<number, CardData> {
  const zones = mapGameStateToZones(state);
  const all = [...zones.hand, ...zones.battlefield, ...zones.graveyard, ...zones.exile];
  return new Map(all.map((card) => [card.objectId, card]));
}

/** Two copies of a card in hand make the same play, so they share a button. */
function mergeCopies(options: PlayOption[], option: PlayOption): PlayOption[] {
  const same = options.find((existing) => existing.label === option.label
    && existing.action.actionType === option.action.actionType
    && existing.action.actionType !== LegalActionType.ACTIVATE_ABILITY);
  if (same) {
    same.copies += 1;
    return options;
  }
  return [...options, option];
}

/** The plays the player can start from the guide, one button each. */
export function playOptions(
  state: GetGameStateResponse,
  legalActions: readonly LegalAction[],
  playerId: string,
): PlayOption[] {
  const cards = cardsById(state);
  const me = state.players.find((player) => player.playerId === playerId);
  const isAffordable = makeAffordabilityCheck(me?.manaPool ?? EMPTY_POOL, legalActions, me?.lifeTotal);
  return legalActions
    .filter((action) => OPTION_ACTIONS.has(action.actionType) && action.objectId != null)
    .map((action) => {
      const card = cards.get(action.objectId!);
      const name = card?.name ?? `card ${action.objectId}`;
      const verb = VERBS[action.actionType as keyof typeof VERBS];
      const label = action.actionType === LegalActionType.ACTIVATE_ABILITY && action.description
        ? `${verb} ${name}: ${abilityLabel(action.description)}`
        : `${verb} ${name}`;
      const cost = action.manaCost ?? card?.manaCost ?? [];
      const affordable = isAffordable(cost);
      return { action, card, label, affordable, copies: 1 };
    })
    .reduce<PlayOption[]>(mergeCopies, [])
    .sort((a, b) => Number(b.affordable) - Number(a.affordable));
}

function isTyping(target: EventTarget | null): boolean {
  return target instanceof HTMLElement
    && (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName));
}

/** A line that says what the player can do now, with a button for each play. */
export function TurnGuide() {
  const gameState = useGameStore((s) => s.gameState);
  const legalActions = useGameStore((s) => s.legalActions);
  const isSubmitting = useGameStore((s) => s.isSubmitting);
  const playerId = useLobbyStore((s) => s.playerId);
  const pendingCast = useUiStore((s) => s.pendingCast);
  const startCasting = useUiStore((s) => s.startCasting);
  const { playLand } = useGameActions();

  const options = useMemo(
    () => (gameState && playerId ? playOptions(gameState, legalActions, playerId) : []),
    [gameState, legalActions, playerId],
  );

  const choose = (option: PlayOption) => {
    const { action, card } = option;
    const objectId = action.objectId!;
    if (action.actionType === LegalActionType.PLAY_LAND) {
      void playLand(objectId);
      return;
    }
    startCasting({
      objectId,
      cardName: card?.name ?? option.label,
      manaValue: card?.manaValue ?? 0,
      manaCost: action.manaCost ?? card?.manaCost,
      targetRequirements: action.targetRequirements,
      ...(action.actionType === LegalActionType.ACTIVATE_ABILITY
        ? { abilityIndex: action.abilityIndex ?? 0, abilityDescription: action.description ? abilityLabel(action.description) : undefined }
        : {}),
    });
  };

  const canChoose = !pendingCast && !isSubmitting;

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (!canChoose || isTyping(event.target) || event.altKey || event.ctrlKey || event.metaKey) return;
      if (document.querySelector('[role="dialog"]')) return;
      const index = Number(event.key) - 1;
      if (!Number.isInteger(index) || index < 0 || index >= Math.min(options.length, MAX_SHORTCUT_OPTIONS)) return;
      event.preventDefault();
      choose(options[index]);
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  });

  if (!gameState || !playerId) return null;
  const hint = turnHint(gameState, playerId, legalActions);
  if (!hint) return null;

  return (
    <div
      role="region"
      aria-label="What you can do now"
      style={{ display: 'flex', flexDirection: 'column', gap: '6px', padding: '6px 10px', background: 'var(--color-surface)', borderRadius: 'var(--radius)' }}
    >
      <p role="status" aria-live="polite" style={{ margin: 0, fontSize: '0.9rem', fontWeight: 600 }}>{hint}</p>
      {options.length > 0 && (
        <div style={{ display: 'flex', gap: '6px', flexWrap: 'wrap' }}>
          {options.map((option, index) => {
            const shortcut = index < MAX_SHORTCUT_OPTIONS ? String(index + 1) : undefined;
            const cost = option.action.manaCost ?? option.card?.manaCost;
            return (
              <button
                key={`${option.action.actionType}-${option.action.objectId}-${option.action.abilityIndex ?? 0}`}
                type="button"
                disabled={!canChoose}
                onClick={() => choose(option)}
                aria-keyshortcuts={shortcut}
                title={[shortcut ? `Shortcut: ${shortcut}` : '', option.affordable ? '' : NOT_ENOUGH_MANA].filter(Boolean).join('. ')}
                style={{
                  opacity: option.affordable && canChoose ? 1 : 0.55,
                  borderStyle: option.affordable ? 'solid' : 'dashed',
                  display: 'inline-flex', alignItems: 'center', gap: '6px', minHeight: '36px',
                  padding: '6px 12px', borderRadius: 'var(--radius)', cursor: canChoose ? 'pointer' : 'not-allowed',
                  borderWidth: '2px', borderColor: 'var(--color-gold)', background: 'var(--color-bg-secondary)', color: 'var(--color-text)',
                  fontSize: '0.85rem',
                }}
              >
                {shortcut && <kbd aria-hidden="true" style={{ fontSize: '0.7rem', opacity: 0.7 }}>{shortcut}</kbd>}
                <span>{option.label}{option.copies > 1 ? ` (x${option.copies})` : ''}</span>
                {cost && cost.length > 0 && <ManaCost symbols={cost} size={14} />}
                {!option.affordable && <span style={{ fontSize: '0.7rem', color: 'var(--color-text-muted)' }}>(needs more mana)</span>}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
