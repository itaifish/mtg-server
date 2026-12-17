import { useState, type FormEvent } from 'react';
import type { DecklistEntry } from '@/types/models';
import { useApiClient } from '@/api/hooks';
import { useLobbyStore } from '@/stores/lobbyStore';
import { Modal, Input, Button } from '@/components/shared';
import { DeckPicker } from './DeckPicker';
import { rememberDeckName } from './deckNames';
import { parseDeckText } from '@/utils/decklist';

interface JoinGameDialogProps {
  gameId: string;
  /** Missing when the game came from an invite link and is not on the current page of the list. */
  gameName?: string;
  onClose: () => void;
}

const errorStyle: React.CSSProperties = { color: 'var(--color-danger-text, var(--color-danger))', fontSize: '0.85rem' };

export function JoinGameDialog({ gameId, gameName, onClose }: JoinGameDialogProps) {
  const client = useApiClient();
  const { joinGame, isJoining, playerName, setPlayerName } = useLobbyStore();
  const joinError = useLobbyStore((s) => s.error);
  const [deckText, setDeckText] = useState('');
  const [decklist, setDecklist] = useState<DecklistEntry[]>([]);
  const [sideboard, setSideboard] = useState<DecklistEntry[]>([]);
  const [deckName, setDeckName] = useState<string | null>(null);
  const [error, setError] = useState('');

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
    if (!playerName.trim()) { setError('Player name is required'); return; }
    const parsed = decklist.length > 0 ? null : parseDeckText(deckText);
    const finalDecklist = decklist.length > 0 ? decklist : parsed!.main;
    const finalSideboard = parsed ? parsed.sideboard : sideboard;
    if (finalDecklist.length === 0) { setError('Decklist must have at least one card'); return; }
    setError('');
    await joinGame(client, gameId, playerName.trim(), finalDecklist, finalSideboard);
    if (deckName && useLobbyStore.getState().gameId === gameId) rememberDeckName(gameId, deckName);
  };

  return (
    <Modal title="Join Game" onClose={onClose}>
      <form onSubmit={(e) => void handleSubmit(e)} style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
        <p style={{ margin: 0, color: 'var(--color-text-muted)', fontSize: '0.85rem' }}>
          {gameName ? `Joining ${gameName}` : `Joining game ${gameId}`}
        </p>
        <Input label="Player Name" value={playerName} onChange={(e) => setPlayerName(e.target.value)} />
        <DeckPicker onSelect={handleDeckPick} />
        <div style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
          <label htmlFor="join-decklist" style={{ fontSize: '0.85rem', color: 'var(--color-text-muted)' }}>Or paste a decklist</label>
          <textarea id="join-decklist" value={deckText} onChange={(e) => { setDeckText(e.target.value); setDecklist([]); setSideboard([]); setDeckName(null); }} placeholder={'4 Lightning Bolt\n4 Mountain'} rows={6}
            style={{ padding: '8px 12px', borderRadius: 'var(--radius)', border: 'var(--border-width) var(--border-style) var(--color-border)', background: 'var(--color-bg-secondary)', color: 'var(--color-text)', resize: 'vertical' }} />
        </div>
        {error && <span style={errorStyle} role="alert">{error}</span>}
        {!error && joinError && <span style={errorStyle} role="alert">{`Could not join: ${joinError}`}</span>}
        <Button type="submit" loading={isJoining}>Join</Button>
      </form>
    </Modal>
  );
}
