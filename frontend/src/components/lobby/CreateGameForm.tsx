import { useState, type FormEvent } from 'react';
import { GameFormat, MatchLength, TimeBank } from '@/types/enums';
import type { MatchLength as MatchLengthValue, TimeBank as TimeBankValue } from '@/types/enums';
import type { DecklistEntry } from '@/types/models';
import { useApiClient } from '@/api/hooks';
import { useLobbyStore } from '@/stores/lobbyStore';
import { Button, Input } from '@/components/shared';
import type { BotOpponentDeck } from '@/types/api';
import { BotOpponentField } from './BotOpponentField';
import { BOT_OPPONENT_TEXT } from './botOpponent';
import { CREATE_GAME_TEXT } from './createGameText';
import { DeckPicker } from './DeckPicker';
import { rememberDeckName } from './deckNames';
import { useBotOpponent } from './useBotOpponent';
import { parseDeckText } from '@/utils/decklist';

/** The server records every game under one format, so the lobby does not offer a choice. Both preset decks are Modern decks. */
const GAME_FORMAT = GameFormat.MODERN;

const TIME_BANK_OPTIONS: { value: TimeBankValue | ''; label: string }[] = [
  { value: '', label: 'No clock' },
  { value: TimeBank.TEN_MINUTES, label: '10 minutes each' },
  { value: TimeBank.TWENTY_FIVE_MINUTES, label: '25 minutes each' },
  { value: TimeBank.FIFTY_MINUTES, label: '50 minutes each' },
];

const MATCH_LENGTH_OPTIONS: { value: MatchLengthValue | ''; label: string }[] = [
  { value: '', label: 'Single game' },
  { value: MatchLength.BEST_OF_ONE, label: 'Match, best of one' },
  { value: MatchLength.BEST_OF_THREE, label: 'Match, best of three' },
];

function asMatchLength(value: string): MatchLengthValue | undefined {
  return MATCH_LENGTH_OPTIONS.find((option) => option.value === value)?.value || undefined;
}

const selectStyle: React.CSSProperties = { padding: '8px 12px', borderRadius: 'var(--radius)', border: 'var(--border-width) var(--border-style) var(--color-border)', background: 'var(--color-bg-secondary)', color: 'var(--color-text)' };

function asTimeBank(value: string): TimeBankValue | undefined {
  return TIME_BANK_OPTIONS.find((option) => option.value === value)?.value || undefined;
}

export function CreateGameForm() {
  const client = useApiClient();
  const { createGame, isCreating, playerName, setPlayerName } = useLobbyStore();
  const [gameName, setGameName] = useState('');
  const [deckText, setDeckText] = useState('');
  const [decklist, setDecklist] = useState<DecklistEntry[]>([]);
  const [sideboard, setSideboard] = useState<DecklistEntry[]>([]);
  const [deckName, setDeckName] = useState<string | null>(null);
  const [timeBank, setTimeBank] = useState<TimeBankValue | undefined>(undefined);
  const [matchLength, setMatchLength] = useState<MatchLengthValue | undefined>(undefined);
  const [error, setError] = useState('');
  const botStatus = useBotOpponent(client);
  const [vsBotAsked, setVsBotAsked] = useState(false);
  const [botDeck, setBotDeck] = useState<BotOpponentDeck | null>(null);
  const vsBot = vsBotAsked && botStatus.kind === 'available';
  const trainedDeckIds = vsBot ? botStatus.trainedDeckIds : undefined;

  const handleDeckPick = (
    entries: DecklistEntry[],
    sideboardEntries: DecklistEntry[],
    text: string,
    name: string,
  ) => {
    setDecklist(entries);
    setSideboard(sideboardEntries);
    setDeckText(text);
    setDeckName(name);
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!gameName.trim()) { setError('Game name is required'); return; }
    if (!playerName.trim()) { setError('Player name is required'); return; }
    const parsed = decklist.length > 0 ? null : parseDeckText(deckText);
    const finalDecklist = decklist.length > 0 ? decklist : parsed!.main;
    const finalSideboard = parsed ? parsed.sideboard : sideboard;
    if (finalDecklist.length === 0) { setError('Decklist must have at least one card'); return; }
    if (vsBot && !botDeck) { setError(BOT_OPPONENT_TEXT.noBotDeck); return; }
    setError('');
    if (vsBot && botDeck) {
      await createGame(client, GAME_FORMAT, gameName.trim(), playerName.trim(), finalDecklist, finalSideboard, timeBank, matchLength, botDeck);
    } else if (matchLength) {
      await createGame(client, GAME_FORMAT, gameName.trim(), playerName.trim(), finalDecklist, finalSideboard, timeBank, matchLength);
    } else if (timeBank) {
      await createGame(client, GAME_FORMAT, gameName.trim(), playerName.trim(), finalDecklist, finalSideboard, timeBank);
    } else {
      await createGame(client, GAME_FORMAT, gameName.trim(), playerName.trim(), finalDecklist, finalSideboard);
    }
    const createdGameId = useLobbyStore.getState().gameId;
    if (createdGameId && deckName) rememberDeckName(createdGameId, deckName);
  };

  return (
    <form onSubmit={(e) => void handleSubmit(e)} className="panel" style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
      <h2 className="heading-sm">{CREATE_GAME_TEXT.heading}</h2>
      <Input label="Game Name" value={gameName} onChange={(e) => setGameName(e.target.value)} placeholder="Friday Night Magic" />
      <Input label="Player Name" value={playerName} onChange={(e) => setPlayerName(e.target.value)} placeholder="Your name" />
      <DeckPicker onSelect={handleDeckPick} trainedDeckIds={trainedDeckIds} />
      <div style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
        <label htmlFor="decklist" style={{ fontSize: '0.85rem', color: 'var(--color-text-muted)' }}>Or paste a decklist</label>
        <textarea
          id="decklist"
          value={deckText}
          onChange={(e) => { setDeckText(e.target.value); setDecklist([]); setSideboard([]); setDeckName(null); }}
          placeholder={'4 Lightning Bolt\n4 Mountain'}
          rows={6}
          style={{ padding: '8px 12px', borderRadius: 'var(--radius)', border: 'var(--border-width) var(--border-style) var(--color-border)', background: 'var(--color-bg-secondary)', color: 'var(--color-text)', resize: 'vertical' }}
        />
      </div>
      <BotOpponentField
        status={botStatus}
        enabled={vsBotAsked}
        onEnabledChange={(enabled) => { setVsBotAsked(enabled); if (!enabled) setBotDeck(null); }}
        onDeckPick={(botDecklist, botSideboard) => setBotDeck({ decklist: botDecklist, sideboard: botSideboard })}
        onDeckClear={() => setBotDeck(null)}
      />
      {error && <span style={{ color: 'var(--color-danger-text, var(--color-danger))', fontSize: '0.85rem' }} role="alert">{error}</span>}
      <div style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
        <label htmlFor="time-bank" style={{ fontSize: '0.85rem', color: 'var(--color-text-muted)' }}>Time bank</label>
        <select
          id="time-bank"
          value={timeBank ?? ''}
          onChange={(e) => setTimeBank(asTimeBank(e.target.value))}
          style={{ padding: '8px 12px', borderRadius: 'var(--radius)', border: 'var(--border-width) var(--border-style) var(--color-border)', background: 'var(--color-bg-secondary)', color: 'var(--color-text)' }}
        >
          {TIME_BANK_OPTIONS.map((option) => (
            <option key={option.value} value={option.value}>{option.label}</option>
          ))}
        </select>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
        <label htmlFor="match-length" style={{ fontSize: '0.85rem', color: 'var(--color-text-muted)' }}>Match</label>
        <select
          id="match-length"
          value={matchLength ?? ''}
          onChange={(e) => setMatchLength(asMatchLength(e.target.value))}
          style={selectStyle}
        >
          {MATCH_LENGTH_OPTIONS.map((option) => (
            <option key={option.value} value={option.value}>{option.label}</option>
          ))}
        </select>
      </div>
      <Button type="submit" loading={isCreating}>{vsBot ? BOT_OPPONENT_TEXT.submitLabel : CREATE_GAME_TEXT.submitLabel}</Button>
    </form>
  );
}
