import { useState } from 'react';
import { PlayOrDraw } from '@/types/enums';
import type { MatchDeck, MatchView } from '@/types/api';
import type { DecklistEntry } from '@/types/models';
import { Button } from '@/components/shared';
import { cardCount, deckProblem, moveCard } from './deckSwap';
import type { DeckPart } from './deckSwap';
import { SideboardingCountdown } from './sideboardingCountdown';

interface SideboardingScreenProps {
  match: MatchView;
  playerId: string;
  onSubmitDeck: (deck: MatchDeck) => void;
  onChoose: (choice: PlayOrDraw) => void;
  busy?: boolean;
  error?: string | null;
}

const PART_LABEL = { decklist: 'Main deck', sideboard: 'Sideboard' } as const satisfies Record<DeckPart, string>;
const MOVE_LABEL = { decklist: 'To sideboard', sideboard: 'To main deck' } as const satisfies Record<DeckPart, string>;
const CHOICE_LABEL = { [PlayOrDraw.PLAY]: 'Play first', [PlayOrDraw.DRAW]: 'Draw first' } as const satisfies Record<PlayOrDraw, string>;
const PARTS: DeckPart[] = ['decklist', 'sideboard'];
const CHOICES: PlayOrDraw[] = [PlayOrDraw.PLAY, PlayOrDraw.DRAW];

function DeckColumn({ part, entries, onMove }: { part: DeckPart; entries: DecklistEntry[]; onMove: (cardName: string) => void }) {
  return (
    <section aria-label={PART_LABEL[part]} style={{ flex: 1, minWidth: '220px' }}>
      <h4 style={{ margin: '0 0 6px' }}>{`${PART_LABEL[part]} (${cardCount(entries)})`}</h4>
      <ul style={{ listStyle: 'none', margin: 0, padding: 0, display: 'flex', flexDirection: 'column', gap: '4px' }}>
        {entries.map((entry) => (
          <li key={entry.cardName} style={{ display: 'flex', gap: '8px', alignItems: 'center', justifyContent: 'space-between' }}>
            <span>{`${entry.count} ${entry.cardName}`}</span>
            <Button variant="secondary" aria-label={`${MOVE_LABEL[part]}: ${entry.cardName}`} onClick={() => onMove(entry.cardName)} style={{ padding: '2px 8px' }}>
              {MOVE_LABEL[part]}
            </Button>
          </li>
        ))}
      </ul>
    </section>
  );
}

/**
 * Between games: move cards between main deck and sideboard, and let the
 * loser pick play or draw. Local edits replace the server's deck until the
 * parent remounts the screen for the next break between games.
 */
export function SideboardingScreen({ match, playerId, onSubmitDeck, onChoose, busy, error }: SideboardingScreenProps) {
  const [edited, setDeck] = useState<MatchDeck | null>(null);
  const deck = edited ?? match.yourDeck ?? null;
  const gameCount = match.games.length;

  const me = match.players.find((player) => player.playerId === playerId);
  const opponent = match.players.find((player) => player.playerId !== playerId);
  const isChooser = match.playOrderChooser === playerId;
  const chooserName = match.players.find((player) => player.playerId === match.playOrderChooser)?.name;
  const problem = deck ? deckProblem(deck) : null;

  return (
    <div className="panel" role="dialog" aria-label="Sideboarding" style={{ display: 'flex', flexDirection: 'column', gap: '12px', maxWidth: '720px' }}>
      <h3 style={{ margin: 0 }}>{`Sideboarding for game ${gameCount + 1}`}</h3>
      {match.sideboardingDeadline && <SideboardingCountdown deadline={match.sideboardingDeadline} />}
      {deck && (
        <div style={{ display: 'flex', gap: '16px', flexWrap: 'wrap' }}>
          {PARTS.map((part) => (
            <DeckColumn key={part} part={part} entries={deck[part]} onMove={(cardName) => setDeck(moveCard(deck, cardName, part))} />
          ))}
        </div>
      )}
      {problem && <span role="alert" style={{ color: 'var(--color-danger)' }}>{problem}</span>}
      {error && <span role="alert" style={{ color: 'var(--color-danger)' }}>{error}</span>}
      <div style={{ display: 'flex', gap: '8px', alignItems: 'center', flexWrap: 'wrap' }}>
        <Button disabled={!deck || problem !== null} loading={busy} onClick={() => deck && onSubmitDeck(deck)}>
          {me?.deckSubmitted ? 'Update deck' : 'Submit deck'}
        </Button>
        {me?.deckSubmitted && <span>Deck submitted.</span>}
        {opponent && <span>{opponent.deckSubmitted ? `${opponent.name} is ready.` : `${opponent.name} is sideboarding.`}</span>}
      </div>
      {isChooser ? (
        <div role="group" aria-label="Play or draw" style={{ display: 'flex', gap: '8px', alignItems: 'center' }}>
          <span>You lost the last game, so you choose:</span>
          {CHOICES.map((choice) => (
            <Button key={choice} variant={match.playOrDraw === choice ? 'primary' : 'secondary'} aria-pressed={match.playOrDraw === choice} disabled={busy} onClick={() => onChoose(choice)}>
              {CHOICE_LABEL[choice]}
            </Button>
          ))}
        </div>
      ) : (
        chooserName && <span>{match.playOrDraw ? `${chooserName} chose to ${CHOICE_LABEL[match.playOrDraw].toLowerCase()}.` : `${chooserName} chooses play or draw.`}</span>
      )}
    </div>
  );
}
