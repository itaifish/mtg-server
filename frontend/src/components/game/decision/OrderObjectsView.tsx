import { useState } from 'react';
import { Button } from '@/components/shared';
import { useCardImage } from '@/hooks/useCardImage';
import type { CardInfo, OrderObjectsDecision } from '@/types/api';
import { ConfirmBar } from './ConfirmBar';

const ROW_IMAGE_WIDTH = 44;
/** A list longer than this drops the card pictures and gains the buttons that move a card to either end. */
const LONG_LIST = 8;
const FIRST = 0;

function longListNote(count: number): string {
  return `${count} cards. Confirm to keep them as listed, or move the ones you care about.`;
}

interface OrderObjectsViewProps {
  decision: OrderObjectsDecision;
  submitting: boolean;
  onAnswer: (objectIds: number[]) => void;
}

function OrderRow({
  card,
  index,
  count,
  compact,
  submitting,
  onMove,
}: {
  card: CardInfo;
  index: number;
  count: number;
  compact: boolean;
  submitting: boolean;
  onMove: (from: number, to: number) => void;
}) {
  const imageUrl = useCardImage(compact ? undefined : card.oracleId);
  const last = count - 1;
  const moveButton = (label: string, mark: string, to: number, disabled: boolean) => (
    <Button
      variant="secondary"
      aria-label={label}
      disabled={submitting || disabled}
      onClick={() => onMove(index, to)}
      style={{ padding: '2px 10px' }}
    >
      <span aria-hidden="true">{mark}</span>
    </Button>
  );
  return (
    <div
      style={{
        display: 'flex',
        alignItems: 'center',
        gap: '8px',
        padding: compact ? '2px 8px' : '4px 8px',
        background: 'var(--color-bg-secondary)',
        border: '1px solid var(--color-border)',
        borderRadius: 'var(--radius)',
      }}
    >
      <span style={{ width: '24px', color: 'var(--color-text-muted)', fontSize: '0.8rem' }}>
        {index + 1}.
      </span>
      {imageUrl && (
        <img src={imageUrl} alt="" width={ROW_IMAGE_WIDTH} style={{ borderRadius: '4px', display: 'block' }} />
      )}
      <span style={{ flex: 1, fontSize: '0.85rem' }}>{card.name}</span>
      {compact && moveButton(`Move ${card.name} to first`, '⤒', FIRST, index === FIRST)}
      {moveButton(`Move ${card.name} up`, '↑', index - 1, index === FIRST)}
      {moveButton(`Move ${card.name} down`, '↓', index + 1, index === last)}
      {compact && moveButton(`Move ${card.name} to last`, '⤓', last, index === last)}
    </div>
  );
}

export function OrderObjectsView({ decision, submitting, onAnswer }: OrderObjectsViewProps) {
  const [order, setOrder] = useState<number[]>(decision.objectIds);
  const [moveNote, setMoveNote] = useState('');
  const cardsById = new Map(decision.cards.map((card) => [card.objectId, card]));
  const compact = order.length > LONG_LIST;

  const move = (from: number, to: number) => {
    const name = cardsById.get(order[from])?.name;
    if (name) setMoveNote(`${name} is now ${to + 1} of ${order.length}.`);
    setOrder((current) => {
      const next = [...current];
      const [moved] = next.splice(from, 1);
      next.splice(to, 0, moved);
      return next;
    });
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
      {/* WCAG 4.1.3: a move changes the list without moving focus, so a status line says where the card went. */}
      <div role="status" className="sr-only">{moveNote}</div>
      {compact && (
        <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>{longListNote(order.length)}</div>
      )}
      <div className="focus-inside" style={{ display: 'flex', flexDirection: 'column', gap: compact ? '3px' : '6px' }}>
        {order.map((objectId, index) => {
          const card = cardsById.get(objectId);
          if (!card) {
            return (
              <div key={objectId} style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>
                Unknown card #{objectId}
              </div>
            );
          }
          return (
            <OrderRow
              key={objectId}
              card={card}
              index={index}
              count={order.length}
              compact={compact}
              submitting={submitting}
              onMove={move}
            />
          );
        })}
      </div>
      <ConfirmBar>
        <Button variant="primary" disabled={submitting} onClick={() => onAnswer(order)}>
          Confirm Order
        </Button>
      </ConfirmBar>
    </div>
  );
}
