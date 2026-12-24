import { useState, useEffect } from 'react';
import { storage } from '@/services/storage';
import { Select } from '@/components/shared';
import { countCards, parseDeckText } from '@/utils/decklist';
import { PRESET_DECKS } from '@/utils/presetDecks';
import type { DecklistEntry } from '@/types/models';
import { BOT_OPPONENT_TEXT } from './botOpponent';

interface DeckPickerProps {
  onSelect: (decklist: DecklistEntry[], sideboard: DecklistEntry[], deckText: string, deckName: string) => void;
  /** Called when the player picks the empty option after a deck. */
  onClear?: () => void;
  /** The label of the select. Two pickers on one form need different labels. */
  label?: string;
  /** The ids of the preset decks to mark as decks the bot was trained on. */
  trainedDeckIds?: readonly string[];
}

const DEFAULTS = {
  label: 'Deck',
  trainedDeckIds: [],
} as const satisfies Pick<DeckPickerProps, 'label' | 'trainedDeckIds'>;
const PICKER_VALUES = {
  noDeck: '',
  presetPrefix: 'preset:',
  savedPrefix: 'saved:',
} as const;
const PRESET_BY_VALUE: Readonly<Record<string, { name: string; text: string }>> = Object.fromEntries(
  PRESET_DECKS.map((deck) => [`${PICKER_VALUES.presetPrefix}${deck.id}`, deck]),
);

async function deckFor(value: string): Promise<{ name: string; text: string } | null> {
  const preset = PRESET_BY_VALUE[value];
  if (preset !== undefined) return preset;
  const name = value.slice(PICKER_VALUES.savedPrefix.length);
  const text = await storage.loadDeck(name);
  return text === null ? null : { name, text };
}

export function DeckPicker({ onSelect, onClear, label = DEFAULTS.label, trainedDeckIds = DEFAULTS.trainedDeckIds }: DeckPickerProps) {
  const [deckNames, setDeckNames] = useState<string[]>([]);
  const [selected, setSelected] = useState<string>(PICKER_VALUES.noDeck);
  const [summary, setSummary] = useState('');

  useEffect(() => {
    storage.listDecks().then(setDeckNames);
  }, []);

  const handleChange = async (value: string) => {
    setSelected(value);
    if (value === PICKER_VALUES.noDeck) { setSummary(''); onClear?.(); return; }
    const picked = await deckFor(value);
    if (picked?.text) {
      const deck = parseDeckText(picked.text);
      setSummary(`${countCards(deck.main)} cards, ${countCards(deck.sideboard)} in the sideboard`);
      onSelect(deck.main, deck.sideboard, picked.text, picked.name);
    }
  };

  const options = [
    { value: PICKER_VALUES.noDeck, label: 'Choose a deck' },
    ...PRESET_DECKS.map((deck) => ({
      value: `${PICKER_VALUES.presetPrefix}${deck.id}`,
      label: `Preset: ${deck.name}${trainedDeckIds.includes(deck.id) ? BOT_OPPONENT_TEXT.trainedSuffix : ''}`,
    })),
    ...deckNames.map((d) => ({ value: `${PICKER_VALUES.savedPrefix}${d}`, label: `Saved: ${d}` })),
  ];

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
      <Select label={label} options={options} value={selected} onChange={(e) => handleChange(e.target.value)} />
      {summary && <span style={{ fontSize: '0.85rem', color: 'var(--color-text-muted)' }} aria-live="polite">{summary}</span>}
    </div>
  );
}
