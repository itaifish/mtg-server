import { useState, useEffect } from 'react';
import { storage } from '@/services/storage';
import { Select } from '@/components/shared';
import { parseDeckText } from '@/utils/decklist';
import type { DecklistEntry } from '@/types/models';

interface DeckPickerProps {
  onSelect: (decklist: DecklistEntry[], sideboard: DecklistEntry[], deckText: string) => void;
}

export function DeckPicker({ onSelect }: DeckPickerProps) {
  const [deckNames, setDeckNames] = useState<string[]>([]);
  const [selected, setSelected] = useState('');

  useEffect(() => {
    storage.listDecks().then(setDeckNames);
  }, []);

  const handleChange = async (name: string) => {
    setSelected(name);
    if (!name) return;
    const content = await storage.loadDeck(name);
    if (content) {
      const deck = parseDeckText(content);
      onSelect(deck.main, deck.sideboard, content);
    }
  };

  const options = [
    { value: '', label: 'Select a saved deck' },
    ...deckNames.map((d) => ({ value: d, label: d })),
  ];

  return <Select label="Deck" options={options} value={selected} onChange={(e) => handleChange(e.target.value)} />;
}
