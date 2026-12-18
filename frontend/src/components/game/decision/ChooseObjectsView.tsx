import { useId, useMemo, useState } from 'react';
import { Button, WithShortcut } from '@/components/shared';
import { useCardImage } from '@/hooks/useCardImage';
import { shortcutFor, shortcutProps } from '@/hooks/useNumberShortcuts';
import type { SpellTarget } from '@/types/actions';
import type { CardInfo, ChooseObjectsDecision, GetGameStateResponse } from '@/types/api';
import type { PlayerInfo } from '@/types/models';
import { ManaCost } from '../ManaCost';
import { ConfirmBar } from './ConfirmBar';
import { DecisionCard } from './DecisionCard';
import { choiceNotes } from './choiceNotes';

const OBJECT_KEY_PREFIX = 'object:';
const PLAYER_KEY_PREFIX = 'player:';
const HIDDEN_CARD_LABEL = 'Face-down card';
const AMOUNT_INPUT_WIDTH = '56px';
const ONE_PICK = 1;
// WCAG 2.5.8: the smallest target is 24 by 24 CSS pixels.
const REMOVE_BUTTON_SIZE = '24px';
export const SEEN_CARDS_LABEL = 'Also seen, not choosable';
export const NOT_CHOOSABLE_LABEL = 'Not choosable';
const SEEN_CARD_WIDTH = '112px';
const TYPE_SEPARATOR = ' ';

export function decisionTargetKey(target: SpellTarget): string {
  return 'object' in target
    ? `${OBJECT_KEY_PREFIX}${target.object.objectId}`
    : `${PLAYER_KEY_PREFIX}${target.player.playerId}`;
}

/** The cards of the decision that no legal target names, in the order the server sent them. */
export function seenOnlyCards(decision: ChooseObjectsDecision): CardInfo[] {
  const choosable = new Set(
    decision.legalTargets.flatMap((target) => ('object' in target ? [target.object.objectId] : [])),
  );
  return decision.cards.filter((card) => !choosable.has(card.objectId));
}

function SeenCard({ card }: { card: CardInfo }) {
  const imageUrl = useCardImage(card.oracleId);
  return (
    <li
      style={{
        width: SEEN_CARD_WIDTH,
        background: 'var(--color-bg-secondary)',
        border: '1px dashed var(--color-border)',
        borderRadius: 'var(--radius)',
        overflow: 'hidden',
        fontSize: '0.72rem',
        textAlign: 'center',
      }}
    >
      {imageUrl && (
        <img src={imageUrl} alt="" style={{ width: '100%', display: 'block', filter: 'grayscale(1)' }} />
      )}
      <span style={{ display: 'block', padding: '4px 6px' }}>
        <span style={{ display: 'block', fontWeight: 600 }}>{card.name}</span>
        <span style={{ display: 'block', color: 'var(--color-text-muted)' }}>
          {card.cardTypes.join(TYPE_SEPARATOR)}
        </span>
        {card.manaCost && card.manaCost.length > 0 && (
          <span style={{ display: 'flex', justifyContent: 'center', marginTop: '4px' }}>
            <ManaCost symbols={card.manaCost} size={14} />
          </span>
        )}
        <span style={{ display: 'block', marginTop: '4px', fontStyle: 'italic' }}>{NOT_CHOOSABLE_LABEL}</span>
      </span>
    </li>
  );
}

interface ChooseObjectsViewProps {
  decision: ChooseObjectsDecision;
  players: PlayerInfo[];
  gameState?: GetGameStateResponse | null;
  viewerId?: string;
  submitting: boolean;
  onAnswer: (targets: SpellTarget[]) => void;
}

/**
 * A card or player picker. When allowRepeats is false a chosen target is
 * removed by clicking it again. When it is true each click adds one copy, and
 * each target also has an amount input, so dividing 10 damage takes one edit
 * per recipient instead of ten clicks.
 */
export function ChooseObjectsView({ decision, players, gameState, viewerId, submitting, onAnswer }: ChooseObjectsViewProps) {
  const [selected, setSelected] = useState<SpellTarget[]>([]);
  const cardsById = useMemo(
    () => new Map(decision.cards.map((card) => [card.objectId, card])),
    [decision.cards],
  );
  const seenOnly = useMemo(() => seenOnlyCards(decision), [decision]);
  const seenHeadingId = useId();
  const playerNames = useMemo(
    () => new Map(players.map((player) => [player.playerId, player.name])),
    [players],
  );

  const notes = useMemo(
    () => choiceNotes(decision.legalTargets, gameState ?? null, viewerId),
    [decision.legalTargets, gameState, viewerId],
  );

  const singlePick = decision.max === ONE_PICK;
  // A pick of one cannot repeat a target, so it never shows the amount inputs.
  const repeats = decision.allowRepeats && !singlePick;
  const full = selected.length >= decision.max && !repeats && !singlePick;

  const countOf = (target: SpellTarget) =>
    selected.filter((chosen) => decisionTargetKey(chosen) === decisionTargetKey(target)).length;

  const choose = (target: SpellTarget) => {
    const count = countOf(target);
    if (repeats) {
      if (selected.length < decision.max) setSelected((current) => [...current, target]);
      return;
    }
    setSelected((current) => {
      if (count > 0) return current.filter((chosen) => decisionTargetKey(chosen) !== decisionTargetKey(target));
      if (current.length < decision.max) return [...current, target];
      return singlePick ? [target] : current;
    });
  };

  const setCountOf = (target: SpellTarget, requested: number) => {
    setSelected((current) => {
      const key = decisionTargetKey(target);
      const others = current.filter((chosen) => decisionTargetKey(chosen) !== key);
      const wanted = Number.isFinite(requested) ? Math.floor(requested) : 0;
      const count = Math.max(0, Math.min(wanted, decision.max - others.length));
      return [...others, ...Array.from({ length: count }, () => target)];
    });
  };

  const amountInput = (target: SpellTarget, label: string) => {
    const chosen = countOf(target);
    return (
      <input
        type="number"
        aria-label={`Amount for ${label}`}
        min={0}
        max={chosen + decision.max - selected.length}
        value={chosen}
        disabled={submitting}
        onChange={(event) => setCountOf(target, Number(event.target.value))}
        style={{ width: AMOUNT_INPUT_WIDTH }}
      />
    );
  };

  const removeOne = (target: SpellTarget) => {
    setSelected((current) => {
      const key = decisionTargetKey(target);
      let index = -1;
      for (let position = current.length - 1; position >= 0; position--) {
        if (decisionTargetKey(current[position]) === key) {
          index = position;
          break;
        }
      }
      if (index < 0) return current;
      return [...current.slice(0, index), ...current.slice(index + 1)];
    });
  };

  const countValid = selected.length >= decision.min && selected.length <= decision.max;
  const countLabel = decision.min === decision.max ? `${decision.min}` : `${decision.min} to ${decision.max}`;
  const repeatsChosen = repeats &&
    selected.some((target, index) => selected.findIndex((other) => decisionTargetKey(other) === decisionTargetKey(target)) !== index);

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
      <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>
        Choose {countLabel}. Selected {selected.length}.
      </div>
      <div className="focus-inside" style={{ display: 'flex', gap: '8px', flexWrap: 'wrap' }}>
        {decision.legalTargets.map((target, position) => {
          if ('player' in target) {
            const name = playerNames.get(target.player.playerId) ?? target.player.playerId;
            const note = notes[position];
            const chosen = countOf(target);
            return (
              <div key={decisionTargetKey(target)} style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
                <WithShortcut shortcut={shortcutFor(position)}>
                  <Button
                    variant={chosen > 0 ? 'primary' : 'secondary'}
                    aria-pressed={chosen > 0}
                    disabled={submitting || (chosen === 0 && full)}
                    onClick={() => choose(target)}
                    {...shortcutProps(position)}
                  >
                    {chosen > 0 && !repeats && <span aria-hidden="true">✓</span>}
                    {name}
                    {note ? ` (${note})` : ''}
                    {repeats && chosen > 0 ? ` x${chosen}` : ''}
                  </Button>
                </WithShortcut>
                {repeats && amountInput(target, name)}
              </div>
            );
          }
          const objectId = target.object.objectId;
          const card: CardInfo | undefined = cardsById.get(objectId);
          const chosen = countOf(target);
          return (
            <div key={decisionTargetKey(target)} style={{ position: 'relative' }}>
              {card ? (
                <DecisionCard
                  card={card}
                  selected={chosen > 0}
                  disabled={submitting || (chosen === 0 && full)}
                  onSelect={() => choose(target)}
                  shortcutPosition={position}
                  note={notes[position]}
                />
              ) : (
                <WithShortcut shortcut={shortcutFor(position)}>
                  <Button
                    variant={chosen > 0 ? 'primary' : 'secondary'}
                    aria-pressed={chosen > 0}
                    disabled={submitting}
                    onClick={() => choose(target)}
                    {...shortcutProps(position)}
                  >
                    {HIDDEN_CARD_LABEL}
                  </Button>
                </WithShortcut>
              )}
              {chosen > 0 && (
                <span
                  aria-hidden="true"
                  style={{
                    position: 'absolute',
                    top: '-6px',
                    right: '-6px',
                    background: 'var(--color-gold)',
                    color: 'var(--color-on-gold, var(--color-bg))',
                    borderRadius: '999px',
                    minWidth: '20px',
                    padding: '2px 5px',
                    fontSize: '0.7rem',
                    fontWeight: 800,
                  }}
                >
                  {repeats ? `x${chosen}` : '✓'}
                </span>
              )}
              {repeats && chosen > 0 && (
                <button
                  type="button"
                  aria-label={`Remove one ${card?.name ?? HIDDEN_CARD_LABEL}`}
                  disabled={submitting}
                  onClick={() => removeOne(target)}
                  style={{
                    position: 'absolute',
                    bottom: '-6px',
                    right: '-6px',
                    background: 'var(--color-danger-fill, var(--color-danger))',
                    color: 'var(--color-text)',
                    border: 'none',
                    borderRadius: '999px',
                    width: REMOVE_BUTTON_SIZE,
                    height: REMOVE_BUTTON_SIZE,
                    cursor: 'pointer',
                  }}
                >
                  <span aria-hidden="true">−</span>
                </button>
              )}
              {repeats && amountInput(target, card?.name ?? HIDDEN_CARD_LABEL)}
            </div>
          );
        })}
      </div>
      {seenOnly.length > 0 && (
        <section aria-labelledby={seenHeadingId} style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
          <div id={seenHeadingId} style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>
            {SEEN_CARDS_LABEL}
          </div>
          <ul style={{ display: 'flex', gap: '8px', flexWrap: 'wrap', margin: 0, padding: 0, listStyle: 'none' }}>
            {seenOnly.map((card) => <SeenCard key={card.objectId} card={card} />)}
          </ul>
        </section>
      )}
      {repeatsChosen && (
        <span style={{ fontSize: '0.75rem', color: 'var(--color-text-muted)' }}>
          The same target is chosen more than once.
        </span>
      )}
      <ConfirmBar>
        <Button variant="primary" disabled={submitting || !countValid} onClick={() => onAnswer(selected)}>
          Confirm ({selected.length})
        </Button>
      </ConfirmBar>
    </div>
  );
}
