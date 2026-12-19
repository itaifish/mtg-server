import { useMemo } from 'react';
import { useUiStore } from '@/stores/uiStore';
import type { ViewedZone } from '@/stores/uiStore';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useCardImage } from '@/hooks/useCardImage';
import { useGameActions } from '@/hooks/useGameActions';
import { keepTabInside, useOverlayFocus } from '@/hooks/useOverlayFocus';
import { Button } from '@/components/shared';
import { LegalActionType } from '@/types/enums';
import type { CardInfo, GetGameStateResponse } from '@/types/api';
import { counterLabels } from '@/utils/counterLabel';
import { displayCost } from '@/utils/displayCost';
import { ManaCost } from './ManaCost';
import { optionCost, playOptions } from './playOptions';
import type { PlayOption } from './playOptions';
import { pendingCastOf } from './playOptionCast';
import { usePlayPurposes } from './usePlayPurposes';

interface ZoneText {
  title: string;
  icon: string;
}

const ZONE_TEXT = {
  myGraveyard: { title: 'Your Graveyard', icon: '🪦' },
  opponentGraveyard: { title: "Opponent's Graveyard", icon: '🪦' },
  exile: { title: 'Exile', icon: '🌀' },
} as const satisfies Record<ViewedZone, ZoneText>;

const PLAY_VERBS = {
  [LegalActionType.PLAY_LAND]: 'Play',
  [LegalActionType.CAST_SPELL]: 'Cast',
  [LegalActionType.ACTIVATE_ABILITY]: 'Use',
} as const satisfies Record<PlayOption['kind'], string>;

const NO_CARDS: CardInfo[] = [];
const COST_SYMBOL_SIZE = 12;

function zoneCards(state: GetGameStateResponse, zone: ViewedZone, playerId: string | null): CardInfo[] {
  const graveyards = state.graveyards ?? [];
  switch (zone) {
    case 'myGraveyard':
      return graveyards.find((entry) => entry.playerId === playerId)?.cards ?? NO_CARDS;
    case 'opponentGraveyard':
      return graveyards.find((entry) => entry.playerId !== playerId)?.cards ?? NO_CARDS;
    case 'exile':
      return state.exile ?? NO_CARDS;
    default: {
      const unknown: never = zone;
      return unknown;
    }
  }
}

/**
 * The options for each card of the zone. Two copies of a card share one
 * option (see `playOptions`), so a copy without one takes the option of a
 * copy with the same name in the zone.
 */
function cardOptions(cards: readonly CardInfo[], options: readonly PlayOption[]) {
  const inZone = new Set(cards.map((card) => card.objectId));
  const zoneOptions = options.filter((option) => inZone.has(option.action.objectId!));
  return (card: CardInfo): PlayOption[] => {
    const direct = zoneOptions.filter((option) => option.action.objectId === card.objectId);
    return direct.length > 0 ? direct : zoneOptions.filter((option) => option.card?.name === card.name);
  };
}

interface ZoneCardProps {
  card: CardInfo;
  options: readonly PlayOption[];
  canPlay: boolean;
  onPlay: (option: PlayOption) => void;
}

function CardFace({ card, counters }: { card: CardInfo; counters: string }) {
  const imageUrl = useCardImage(card.oracleId);
  return (
    <>
      {imageUrl ? (
        <img src={imageUrl} alt="" style={{ width: '100%', display: 'block' }} />
      ) : (
        <span style={{ display: 'block', padding: '12px', textAlign: 'center', fontSize: '0.8rem', fontWeight: 600 }}>
          {card.name}
        </span>
      )}
      {counters && (
        <span style={{
          display: 'block', padding: '4px', textAlign: 'center', fontSize: '0.75rem', fontWeight: 600,
          color: 'var(--color-gold-text, var(--color-gold))',
        }}>
          {counters}
        </span>
      )}
    </>
  );
}

const FACE_STYLE = {
  width: '100%', borderRadius: '6px', overflow: 'hidden', padding: 0,
  background: 'var(--color-bg-secondary)', color: 'var(--color-text)', cursor: 'pointer',
} as const;

/**
 * One card of the zone. A card the player can play now has a button for each
 * way to play it, such as casting it with flashback (CR 702.34a). A click on
 * the card plays it too when it has one way. That click repeats the button,
 * so the card is hidden from screen readers and the Tab order.
 */
function ZoneCard({ card, options, canPlay, onPlay }: ZoneCardProps) {
  const selectObject = useUiStore((s) => s.selectObject);
  const counters = counterLabels(card.counters).join(', ');
  const name = counters ? `${card.name}, ${counters}` : card.name;
  const show = () => {
    if (card.objectId != null) selectObject(card.objectId);
  };
  if (options.length === 0) {
    return (
      <div style={{ width: '120px', flexShrink: 0 }}>
        <button type="button" aria-label={`Show ${name}`} onClick={show} style={{ ...FACE_STYLE, border: '1px solid var(--color-border)' }}>
          <CardFace card={card} counters={counters} />
        </button>
      </div>
    );
  }
  const [onlyOption] = options.length === 1 ? options : [];
  return (
    <div style={{ width: '120px', display: 'flex', flexDirection: 'column', gap: '4px', flexShrink: 0 }}>
      <div
        aria-hidden="true"
        onClick={() => (onlyOption && canPlay ? onPlay(onlyOption) : show())}
        style={{ ...FACE_STYLE, border: '2px solid var(--color-gold)' }}
      >
        <CardFace card={card} counters={counters} />
      </div>
      {options.map((option) => (
        <Button
          key={`${option.kind}-${option.action.abilityIndex ?? 0}`}
          variant="primary"
          disabled={!canPlay}
          title={option.label}
          onClick={() => onPlay(option)}
          style={{ fontSize: '0.75rem', padding: '3px 6px', display: 'inline-flex', gap: '4px', alignItems: 'center', justifyContent: 'center' }}
        >
          <span aria-hidden="true">{PLAY_VERBS[option.kind]}</span>
          <span className="sr-only">{option.label}</span>
          {optionCost(option).length > 0 && <ManaCost symbols={displayCost(optionCost(option))} size={COST_SYMBOL_SIZE} />}
        </Button>
      ))}
    </div>
  );
}

/**
 * The cards of a graveyard or of exile. Every player may look at them
 * (CR 404.2, 406.3). The cards the player can play from there are marked and
 * start their cast from here.
 */
export function ZoneOverlay() {
  const viewing = useUiStore((s) => s.viewingZone);
  const close = useUiStore((s) => s.setViewingZone);
  const startCasting = useUiStore((s) => s.startCasting);
  const pendingCast = useUiStore((s) => s.pendingCast);
  const gameState = useGameStore((s) => s.gameState);
  const legalActions = useGameStore((s) => s.legalActions);
  const isSubmitting = useGameStore((s) => s.isSubmitting);
  const playerId = useLobbyStore((s) => s.playerId);
  const { playLand } = useGameActions();
  const { purposeOf } = usePlayPurposes();
  const open = Boolean(viewing && gameState);
  const panelRef = useOverlayFocus<HTMLDivElement>({ active: open });

  const options = useMemo(
    () => (gameState && playerId ? playOptions(gameState, legalActions, playerId, purposeOf) : []),
    [gameState, legalActions, playerId, purposeOf],
  );

  if (!viewing || !gameState) return null;

  const cards = zoneCards(gameState, viewing, playerId);
  const optionsOf = cardOptions(cards, options);
  const { title, icon } = ZONE_TEXT[viewing];
  const canPlay = !pendingCast && !isSubmitting;
  const play = (option: PlayOption) => {
    close(null);
    if (option.kind === LegalActionType.PLAY_LAND) {
      void playLand(option.action.objectId!);
      return;
    }
    startCasting(pendingCastOf(option));
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={title}
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          event.stopPropagation();
          close(null);
        } else if (event.key === 'Tab' && panelRef.current) {
          keepTabInside(event, panelRef.current);
        }
      }}
      style={{
        position: 'absolute', inset: 0, zIndex: 40,
        background: 'var(--color-overlay)', display: 'flex', alignItems: 'center', justifyContent: 'center',
      }}
      onClick={() => close(null)}
    >
      <div
        ref={panelRef}
        tabIndex={-1}
        onClick={(e) => e.stopPropagation()}
        style={{
          background: 'var(--color-surface)', border: '1px solid var(--color-border)',
          borderRadius: 'var(--radius)', padding: '16px', maxWidth: '80vw', maxHeight: '70vh',
          display: 'flex', flexDirection: 'column', gap: '12px',
          boxShadow: '0 8px 32px rgba(0,0,0,0.6)',
        }}
      >
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <span style={{ fontWeight: 700, fontSize: '0.9rem' }}><span aria-hidden="true">{icon} </span>{title} ({cards.length})</span>
          <Button variant="secondary" aria-label="Close" onClick={() => close(null)} style={{ fontSize: '0.75rem', padding: '2px 8px' }}><span aria-hidden="true">✕</span></Button>
        </div>
        {cards.length === 0 ? (
          <div style={{ color: 'var(--color-text-muted)', fontSize: '0.85rem', padding: '16px', textAlign: 'center' }}>Empty</div>
        ) : (
          <div className="focus-inside" style={{ display: 'flex', gap: '8px', flexWrap: 'wrap', overflowY: 'auto', maxHeight: '55vh' }}>
            {cards.map((card, i) => (
              <ZoneCard
                key={card.objectId ?? i}
                card={card}
                options={optionsOf(card)}
                canPlay={canPlay}
                onPlay={play}
              />
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
