import { useState, useEffect } from 'react';
import { storage } from '@/services/storage';
import { Select } from '@/components/shared';
import { countCards, parseDeckText } from '@/utils/decklist';
import { PRESET_DECKS } from '@/utils/presetDecks';
import type { DecklistEntry } from '@/types/models';

interface DeckPickerProps {
  onSelect: (decklist: DecklistEntry[], sideboard: DecklistEntry[], deckText: string, deckName: string) => void;
}

const PRESET_VALUE_PREFIX = 'preset:';
const SAVED_VALUE_PREFIX = 'saved:';
const PRESET_BY_VALUE: Readonly<Record<string, { name: string; text: string }>> = Object.fromEntries(
  PRESET_DECKS.map((deck) => [`${PRESET_VALUE_PREFIX}${deck.id}`, deck]),
);

async function deckFor(value: string): Promise<{ name: string; text: string } | null> {
  const preset = PRESET_BY_VALUE[value];
  if (preset !== undefined) return preset;
  const name = value.slice(SAVED_VALUE_PREFIX.length);
  const text = await storage.loadDeck(name);
  return text === null ? null : { name, text };
}

export function DeckPicker({ onSelect }: DeckPickerProps) {
  const [deckNames, setDeckNames] = useState<string[]>([]);
  const [selected, setSelected] = useState('');
  const [summary, setSummary] = useState('');

  useEffect(() => {
    storage.listDecks().then(setDeckNames);
  }, []);

  const handleChange = async (value: string) => {
    setSelected(value);
    if (!value) { setSummary(''); return; }
    const picked = await deckFor(value);
    if (picked?.text) {
      const deck = parseDeckText(picked.text);
      setSummary(`${countCards(deck.main)} cards, ${countCards(deck.sideboard)} in the sideboard`);
      onSelect(deck.main, deck.sideboard, picked.text, picked.name);
    }
  };

  const options = [
    { value: '', label: 'Choose a deck' },
    ...PRESET_DECKS.map((deck) => ({ value: `${PRESET_VALUE_PREFIX}${deck.id}`, label: `Preset: ${deck.name}` })),
    ...deckNames.map((d) => ({ value: `${SAVED_VALUE_PREFIX}${d}`, label: `Saved: ${d}` })),
  ];

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
      <Select label="Deck" options={options} value={selected} onChange={(e) => handleChange(e.target.value)} />
      {summary && <span style={{ fontSize: '0.85rem', color: 'var(--color-text-muted)' }} aria-live="polite">{summary}</span>}
    </div>
  );
}
