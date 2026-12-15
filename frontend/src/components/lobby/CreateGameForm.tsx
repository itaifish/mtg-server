import { useState, type FormEvent } from 'react';
import { GameFormat } from '@/types/enums';
import type { DecklistEntry } from '@/types/models';
import { useApiClient } from '@/api/hooks';
import { useLobbyStore } from '@/stores/lobbyStore';
import { Button, Input, Select } from '@/components/shared';
import { DeckPicker } from './DeckPicker';
import { parseDeckText } from '@/utils/decklist';

const formatOptions = Object.values(GameFormat).map((f) => ({ value: f, label: f }));

export function CreateGameForm() {
  const client = useApiClient();
  const { createGame, isCreating, playerName, setPlayerName } = useLobbyStore();
  const [format, setFormat] = useState<GameFormat>(GameFormat.STANDARD);
  const [gameName, setGameName] = useState('');
  const [deckText, setDeckText] = useState('');
  const [decklist, setDecklist] = useState<DecklistEntry[]>([]);
  const [sideboard, setSideboard] = useState<DecklistEntry[]>([]);
  const [error, setError] = useState('');

  const handleDeckPick = (
    entries: DecklistEntry[],
    sideboardEntries: DecklistEntry[],
    text: string,
  ) => {
    setDecklist(entries);
    setSideboard(sideboardEntries);
    setDeckText(text);
  };

  const handleSubmit = (e: FormEvent) => {
    e.preventDefault();
    if (!gameName.trim()) { setError('Game name is required'); return; }
    if (!playerName.trim()) { setError('Player name is required'); return; }
    const parsed = decklist.length > 0 ? null : parseDeckText(deckText);
    const finalDecklist = decklist.length > 0 ? decklist : parsed!.main;
    const finalSideboard = parsed ? parsed.sideboard : sideboard;
    if (finalDecklist.length === 0) { setError('Decklist must have at least one card'); return; }
    setError('');
    createGame(client, format, gameName.trim(), playerName.trim(), finalDecklist, finalSideboard);
  };

  return (
    <form onSubmit={handleSubmit} className="panel" style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
      <h3>Create Game</h3>
      <Input label="Game Name" value={gameName} onChange={(e) => setGameName(e.target.value)} placeholder="Friday Night Magic" />
      <Input label="Player Name" value={playerName} onChange={(e) => setPlayerName(e.target.value)} placeholder="Your name" />
      <Select label="Format" options={formatOptions} value={format} onChange={(e) => setFormat(e.target.value as GameFormat)} />
      <DeckPicker onSelect={handleDeckPick} />
      <div style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
        <label htmlFor="decklist" style={{ fontSize: '0.85rem', color: 'var(--color-text-muted)' }}>Or paste a decklist</label>
        <textarea
          id="decklist"
          value={deckText}
          onChange={(e) => { setDeckText(e.target.value); setDecklist([]); setSideboard([]); }}
          placeholder={'4 Lightning Bolt\n4 Mountain'}
          rows={6}
          style={{ padding: '8px 12px', borderRadius: 'var(--radius)', border: 'var(--border-width) var(--border-style) var(--color-border)', background: 'var(--color-bg-secondary)', color: 'var(--color-text)', resize: 'vertical' }}
        />
      </div>
      {error && <span style={{ color: 'var(--color-danger)', fontSize: '0.85rem' }} role="alert">{error}</span>}
      <Button type="submit" loading={isCreating}>Create Game</Button>
    </form>
  );
}
