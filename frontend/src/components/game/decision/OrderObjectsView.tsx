import { useState } from 'react';
import { Button } from '@/components/shared';
import { useCardImage } from '@/hooks/useCardImage';
import type { CardInfo, OrderObjectsDecision } from '@/types/api';
import { ConfirmBar } from './ConfirmBar';

const ROW_IMAGE_WIDTH = 44;

interface OrderObjectsViewProps {
  decision: OrderObjectsDecision;
  submitting: boolean;
  onAnswer: (objectIds: number[]) => void;
}

function OrderRow({
  card,
  index,
  count,
  submitting,
  onMove,
}: {
  card: CardInfo;
  index: number;
  count: number;
  submitting: boolean;
  onMove: (from: number, to: number) => void;
}) {
  const imageUrl = useCardImage(card.oracleId);
  return (
    <div
      style={{
        display: 'flex',
        alignItems: 'center',
        gap: '8px',
        padding: '4px 8px',
        background: 'var(--color-bg-secondary)',
        border: '1px solid var(--color-border)',
        borderRadius: 'var(--radius)',
      }}
    >
      <span style={{ width: '20px', color: 'var(--color-text-muted)', fontSize: '0.8rem' }}>
        {index + 1}.
      </span>
      {imageUrl && (
        <img src={imageUrl} alt="" width={ROW_IMAGE_WIDTH} style={{ borderRadius: '4px', display: 'block' }} />
      )}
      <span style={{ flex: 1, fontSize: '0.85rem' }}>{card.name}</span>
      <Button
        variant="secondary"
        aria-label={`Move ${card.name} up`}
        disabled={submitting || index === 0}
        onClick={() => onMove(index, index - 1)}
        style={{ padding: '2px 10px' }}
      >
        <span aria-hidden="true">↑</span>
      </Button>
      <Button
        variant="secondary"
        aria-label={`Move ${card.name} down`}
        disabled={submitting || index === count - 1}
        onClick={() => onMove(index, index + 1)}
        style={{ padding: '2px 10px' }}
      >
        <span aria-hidden="true">↓</span>
      </Button>
    </div>
  );
}

/** The first row goes on the stack first and so resolves last. */
export function OrderObjectsView({ decision, submitting, onAnswer }: OrderObjectsViewProps) {
  const [order, setOrder] = useState<number[]>(decision.objectIds);
  const [moveNote, setMoveNote] = useState('');
  const cardsById = new Map(decision.cards.map((card) => [card.objectId, card]));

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
      <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>
        Put them in order. The first one goes on the stack first, so it resolves last.
      </div>
      {/* WCAG 4.1.3: a move changes the list without moving focus, so a status line says where the card went. */}
      <div role="status" className="sr-only">{moveNote}</div>
      <div className="focus-inside" style={{ display: 'flex', flexDirection: 'column', gap: '6px', maxHeight: '260px', overflowY: 'auto' }}>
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
