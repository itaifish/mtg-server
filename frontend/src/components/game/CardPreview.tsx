import { useEffect, useMemo, useState } from 'react';
import { useUiStore } from '@/stores/uiStore';
import { useGameStore } from '@/stores/gameStore';
import { useCardImage } from '@/hooks/useCardImage';
import { ManaCost } from './ManaCost';
import { useCardOracle } from './useCardOracle';
import type { CardData } from '@/types/game3d';
import { mapGameStateToZones } from '@/types/game3d';

const HOVER_DELAY_MS = 250;
const PREVIEW_WIDTH = 280;

function findCard(zones: ReturnType<typeof mapGameStateToZones>, objectId: number): CardData | undefined {
  const allCards = [...zones.hand, ...zones.battlefield, ...zones.graveyard, ...zones.stack, ...zones.exile];
  return allCards.find((card) => card.objectId === objectId);
}

interface CardZoomProps {
  card: CardData;
  onClose?: () => void;
}

function CardZoom({ card, onClose }: CardZoomProps) {
  const imageUrl = useCardImage(card.oracleId || undefined);
  const { data: oracle, loading } = useCardOracle(card.oracleId ? card.name : undefined);
  const typeLine = oracle?.typeLine ?? card.cardType;
  // CR 604.3: the server's value counts abilities that define power and toughness in every zone.
  const power = card.power ?? oracle?.power;
  const toughness = card.toughness ?? oracle?.toughness;

  return (
    <div
      style={{
        width: PREVIEW_WIDTH,
        borderRadius: '12px',
        overflow: 'hidden',
        boxShadow: '0 8px 32px rgba(0,0,0,0.5)',
        border: '2px solid var(--color-border)',
        background: 'var(--color-surface)',
        cursor: onClose ? 'pointer' : 'default',
      }}
      onClick={onClose}
    >
      {imageUrl ? (
        <img src={imageUrl} alt={card.name} style={{ width: '100%', display: 'block' }} />
      ) : (
        <div style={{ padding: '24px', textAlign: 'center' }}>
          <div style={{ fontSize: '1.1rem', fontWeight: 600, marginBottom: '8px' }}>{card.name}</div>
          <div style={{ color: 'var(--color-text-muted)', fontSize: '0.85rem' }}>{typeLine}</div>
        </div>
      )}
      <div style={{ padding: '10px 12px', display: 'flex', flexDirection: 'column', gap: '6px' }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '8px' }}>
          <span style={{ fontWeight: 700 }}>{card.name}</span>
          {card.manaCost && card.manaCost.length > 0 && <ManaCost symbols={card.manaCost} size={18} />}
        </div>
        <div style={{ color: 'var(--color-text-muted)', fontSize: '0.8rem' }}>{typeLine}</div>
        {loading && !oracle && (
          <div style={{ color: 'var(--color-text-muted)', fontSize: '0.8rem' }}>Loading card text...</div>
        )}
        {oracle?.oracleText && (
          <div style={{ fontSize: '0.82rem', lineHeight: 1.4, whiteSpace: 'pre-line' }}>
            {oracle.oracleText}
          </div>
        )}
        {!card.oracleId && (
          <div style={{ color: 'var(--color-text-muted)', fontSize: '0.8rem' }}>Token</div>
        )}
        {(power != null || toughness != null) && (
          <div style={{ fontWeight: 700, textAlign: 'right' }}>{power ?? '?'}/{toughness ?? '?'}</div>
        )}
        {card.counters && card.counters.length > 0 && (
          <div style={{ color: 'var(--color-gold)', fontSize: '0.8rem', fontWeight: 600 }}>
            {card.counters.map((counter) =>
              counter.counterType.startsWith('PowerToughness')
                ? `+${counter.count}/+${counter.count}`
                : `${counter.counterType} x${counter.count}`,
            ).join(', ')}
          </div>
        )}
      </div>
    </div>
  );
}

/** Shows the card whose name was clicked, with a close action. */
export function CardPreview() {
  const selectedObjectId = useUiStore((s) => s.selectedObjectId);
  const deselectObject = useUiStore((s) => s.deselectObject);
  const gameState = useGameStore((s) => s.gameState);

  const card = useMemo(() => {
    if (selectedObjectId == null || !gameState) return undefined;
    return findCard(mapGameStateToZones(gameState), selectedObjectId);
  }, [selectedObjectId, gameState]);

  if (!card) return null;

  return (
    <div
      style={{
        position: 'absolute',
        left: '16px',
        top: '50%',
        transform: 'translateY(-50%)',
        zIndex: 90,
        pointerEvents: 'auto',
      }}
    >
      <CardZoom card={card} onClose={deselectObject} />
    </div>
  );
}

/** Shows a large card with oracle text after the pointer rests on a card. */
export function CardHoverPreview() {
  const hoveredObjectId = useUiStore((s) => s.hoveredObjectId);
  const selectedObjectId = useUiStore((s) => s.selectedObjectId);
  const gameState = useGameStore((s) => s.gameState);
  const [visibleObjectId, setVisibleObjectId] = useState<number | null>(null);

  useEffect(() => {
    if (hoveredObjectId == null || selectedObjectId != null) {
      setVisibleObjectId(null);
      return;
    }
    const timer = window.setTimeout(() => setVisibleObjectId(hoveredObjectId), HOVER_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [hoveredObjectId, selectedObjectId]);

  const card = useMemo(() => {
    if (visibleObjectId == null || !gameState) return undefined;
    return findCard(mapGameStateToZones(gameState), visibleObjectId);
  }, [visibleObjectId, gameState]);

  if (!card) return null;

  return (
    <div
      style={{
        position: 'absolute',
        left: '16px',
        top: '72px',
        zIndex: 80,
        pointerEvents: 'none',
      }}
    >
      <CardZoom card={card} />
    </div>
  );
}