import { useState, useEffect, useCallback, useMemo } from 'react';
import { Button, Input, Select } from '@/components/shared';
import { useApiClient } from '@/api/hooks';
import { storage } from '@/services/storage';
import { parseDeckText, countCards } from '@/utils/decklist';
import { modernDeckProblems } from '@/utils/deckValidation';
import { PRESET_DECKS } from '@/utils/presetDecks';
import { cardsMissingFromRegistry, loadImplementedCards } from '@/utils/registryCardNames';
import type { ImplementedCard } from '@/types/api';
import { CardSearch } from './CardSearch';

const STORAGE_KEY = 'mtg-decklist';
const ENTRY_PATTERN = /^(\d+)\s+(.+)$/;

export function DeckBuilderPage() {
  const client = useApiClient();
  const [deckText, setDeckText] = useState(() => localStorage.getItem(STORAGE_KEY) ?? '');
  const [deckName, setDeckName] = useState('');
  const [savedDecks, setSavedDecks] = useState<string[]>([]);
  const [selectedDeck, setSelectedDeck] = useState('');
  const [selectedPreset, setSelectedPreset] = useState('');
  const [loading, setLoading] = useState(false);
  const [implementedCards, setImplementedCards] = useState<ImplementedCard[] | null>(null);

  useEffect(() => { localStorage.setItem(STORAGE_KEY, deckText); }, [deckText]);

  useEffect(() => {
    let cancelled = false;
    loadImplementedCards(client)
      .then((cards) => {
        if (!cancelled) setImplementedCards(cards);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [client]);

  const refreshDecks = useCallback(async () => {
    const decks = await storage.listDecks();
    setSavedDecks(decks);
  }, []);

  useEffect(() => { refreshDecks(); }, [refreshDecks]);

  const handleSave = async () => {
    if (!deckName.trim()) return;
    setLoading(true);
    try {
      await storage.saveDeck(deckName.trim(), deckText);
      await refreshDecks();
      setSelectedDeck(deckName.trim());
    } finally {
      setLoading(false);
    }
  };

  const handleLoad = async () => {
    if (!selectedDeck) return;
    setLoading(true);
    try {
      const content = await storage.loadDeck(selectedDeck);
      if (content !== null) {
        setDeckText(content);
        setDeckName(selectedDeck);
      }
    } finally {
      setLoading(false);
    }
  };

  const handleDelete = async () => {
    if (!selectedDeck) return;
    setLoading(true);
    try {
      await storage.deleteDeck(selectedDeck);
      if (deckName === selectedDeck) setDeckName('');
      setSelectedDeck('');
      await refreshDecks();
    } finally {
      setLoading(false);
    }
  };

  const handlePreset = (presetId: string) => {
    setSelectedPreset(presetId);
    const preset = PRESET_DECKS.find((candidate) => candidate.id === presetId);
    if (!preset) return;
    setDeckText(preset.text);
    setDeckName(preset.name);
  };

  const handleAddCard = useCallback((cardName: string) => {
    setDeckText((text) => {
      const lines = text.split('\n');
      const index = lines.findIndex((line) => {
        const match = line.match(ENTRY_PATTERN);
        return match?.[2].trim() === cardName;
      });
      if (index >= 0) {
        const match = lines[index].match(ENTRY_PATTERN);
        if (match) {
          lines[index] = `${Number(match[1]) + 1} ${match[2]}`;
          return lines.join('\n');
        }
      }
      const trimmed = text.trimEnd();
      return `${trimmed}${trimmed ? '\n' : ''}1 ${cardName}`;
    });
  }, []);

  const deckOptions = [
    { value: '', label: 'Select a deck' },
    ...savedDecks.map((d) => ({ value: d, label: d })),
  ];

  const presetOptions = [
    { value: '', label: 'Load a preset deck' },
    ...PRESET_DECKS.map((preset) => ({ value: preset.id, label: preset.name })),
  ];

  const parsed = parseDeckText(deckText);
  const knownNames = useMemo(
    () => new Set((implementedCards ?? []).map((card) => card.name)),
    [implementedCards],
  );
  const missing = implementedCards
    ? cardsMissingFromRegistry([...parsed.main, ...parsed.sideboard], knownNames)
    : [];
  const mainCount = countCards(parsed.main);
  const sideboardCount = countCards(parsed.sideboard);
  const problems = deckText.trim() ? modernDeckProblems(parsed) : [];

  return (
    <div className="page-container" style={{ maxWidth: '600px', margin: '0 auto', padding: '24px', display: 'flex', flexDirection: 'column', gap: '16px' }}>
      <h1>Deck Builder</h1>
      <p style={{ color: 'var(--color-text-muted)' }}>Enter one card per line: "4 Lightning Bolt"</p>
      <Input label="Deck Name" value={deckName} onChange={(e) => setDeckName(e.target.value)} placeholder="My Deck" />
      <Select label="Preset Decks" options={presetOptions} value={selectedPreset} onChange={(e) => handlePreset(e.currentTarget.value)} />
      <CardSearch cards={implementedCards ?? []} onAdd={handleAddCard} />
      <div style={{ display: 'flex', gap: '8px', alignItems: 'flex-end', flexWrap: 'wrap' }}>
        <div style={{ flex: '1 1 160px' }}>
          <Select label="Saved Decks" options={deckOptions} value={selectedDeck} onChange={(e) => setSelectedDeck(e.currentTarget.value)} />
        </div>
        <Button variant="secondary" onClick={handleLoad} disabled={loading || !selectedDeck} aria-label="Load saved deck">Load</Button>
        <Button variant="secondary" onClick={handleDelete} disabled={loading || !selectedDeck} aria-label="Delete saved deck">Delete</Button>
      </div>
      <label htmlFor="deckbuilder-decklist" style={{ fontSize: '0.85rem', color: 'var(--color-text-muted)' }}>Decklist</label>
      <textarea
        id="deckbuilder-decklist"
        value={deckText}
        onChange={(e) => setDeckText(e.target.value)}
        rows={16}
        placeholder={'4 Lightning Bolt\n20 Mountain'}
        style={{ padding: '12px', borderRadius: 'var(--radius)', border: 'var(--border-width) var(--border-style) var(--color-border)', background: 'var(--color-bg-secondary)', color: 'var(--color-text)', resize: 'vertical', fontFamily: 'monospace' }}
      />
      {missing.length > 0 && (
        <div
          role="alert"
          style={{
            padding: '10px 12px',
            borderRadius: 'var(--radius)',
            border: '1px solid var(--color-gold)',
            background: 'var(--color-bg-secondary)',
            fontSize: '0.8rem',
            lineHeight: 1.45,
          }}
        >
          <strong>The server cannot play these cards yet ({missing.length}):</strong> {missing.join(', ')}
        </div>
      )}
      {problems.length > 0 && (
        <div
          role="status"
          aria-label="Modern deck problems"
          style={{
            padding: '10px 12px',
            borderRadius: 'var(--radius)',
            border: '1px solid var(--color-gold)',
            background: 'var(--color-bg-secondary)',
            fontSize: '0.8rem',
            lineHeight: 1.45,
          }}
        >
          <strong>The server will not accept this deck for a Modern game:</strong>
          <ul style={{ margin: '4px 0 0', paddingLeft: '18px' }}>
            {problems.map((problem) => <li key={problem}>{problem}</li>)}
          </ul>
        </div>
      )}
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '8px', flexWrap: 'wrap' }}>
        <span>Main deck: {mainCount} · Sideboard: {sideboardCount}</span>
        <div style={{ display: 'flex', gap: '8px' }}>
          <Button variant="secondary" onClick={handleSave} disabled={loading || !deckName.trim()}>Save Deck</Button>
          <Button variant="secondary" onClick={() => setDeckText('')}>Clear</Button>
        </div>
      </div>
    </div>
  );
}
