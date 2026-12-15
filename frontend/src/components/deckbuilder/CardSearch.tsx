import { useMemo, useState } from 'react';
import { Input } from '@/components/shared';
import { useCardOracle } from '@/components/game/useCardOracle';
import type { CardFace } from '@/types/api';
import type { ImplementedCard } from '@/types/api';

const MAX_SUGGESTIONS = 8;
const PREVIEW_WIDTH = 280;

function faceText(face: CardFace): string {
  return [
    face.manaCost,
    face.typeLine,
    face.power != null && face.toughness != null ? `${face.power}/${face.toughness}` : '',
  ]
    .filter(Boolean)
    .join(' · ');
}

function CardSearchPreview({ cardName }: { cardName: string }) {
  const { data, loading } = useCardOracle(cardName);

  if (loading) {
    return (
      <div role="status" style={{ color: 'var(--color-text-muted)', fontSize: '0.8rem' }}>
        Loading card text...
      </div>
    );
  }
  if (!data) return null;

  const faces = data.faces?.length
    ? data.faces
    : [
        {
          name: data.name,
          typeLine: data.typeLine,
          oracleText: data.oracleText,
          manaCost: data.manaCost ?? '',
          colors: data.colors ?? [],
          power: data.power,
          toughness: data.toughness,
          loyalty: data.loyalty,
        },
      ];

  return (
    <div
      role="tooltip"
      style={{
        position: 'absolute',
        left: 'calc(100% + 12px)',
        top: 0,
        width: PREVIEW_WIDTH,
        padding: '12px',
        borderRadius: 'var(--radius)',
        border: '1px solid var(--color-border)',
        background: 'var(--color-surface)',
        display: 'flex',
        flexDirection: 'column',
        gap: '10px',
        zIndex: 20,
      }}
    >
      {faces.map((face) => (
        <div key={face.name} style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
          <strong>{face.name}</strong>
          <span style={{ color: 'var(--color-text-muted)', fontSize: '0.8rem' }}>
            {faceText(face)}
          </span>
          {face.oracleText && (
            <span style={{ fontSize: '0.82rem', lineHeight: 1.4, whiteSpace: 'pre-line' }}>
              {face.oracleText}
            </span>
          )}
        </div>
      ))}
    </div>
  );
}

interface CardSearchProps {
  cards: ImplementedCard[];
  onAdd: (cardName: string) => void;
}

/** Autocomplete over the implemented cards. Hovering a result shows its text. */
export function CardSearch({ cards, onAdd }: CardSearchProps) {
  const [query, setQuery] = useState('');
  const [activeIndex, setActiveIndex] = useState(0);
  const [hoveredName, setHoveredName] = useState<string | null>(null);

  const matches = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return [];
    return cards
      .filter((card) => card.name.toLowerCase().includes(needle))
      .slice(0, MAX_SUGGESTIONS);
  }, [cards, query]);

  const choose = (cardName: string) => {
    onAdd(cardName);
    setQuery('');
    setHoveredName(null);
    setActiveIndex(0);
  };

  const onKeyDown = (event: React.KeyboardEvent<HTMLInputElement>) => {
    if (matches.length === 0) return;
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      setActiveIndex((index) => Math.min(index + 1, matches.length - 1));
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      setActiveIndex((index) => Math.max(index - 1, 0));
    } else if (event.key === 'Enter') {
      event.preventDefault();
      const active = matches[Math.min(activeIndex, matches.length - 1)];
      if (active) choose(active.name);
    } else if (event.key === 'Escape') {
      setQuery('');
      setHoveredName(null);
    }
  };

  const open = matches.length > 0;
  const active = matches[Math.min(activeIndex, matches.length - 1)];

  return (
    <div style={{ position: 'relative' }}>
      <Input
        label="Card Search"
        placeholder="Search implemented cards"
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
          setActiveIndex(0);
        }}
        onKeyDown={onKeyDown}
        role="combobox"
        aria-autocomplete="list"
        aria-expanded={open}
        aria-controls="card-search-results"
        aria-activedescendant={open && active ? `card-search-option-${activeIndex}` : undefined}
      />
      {open && (
        <ul
          id="card-search-results"
          role="listbox"
          aria-label="Card suggestions"
          style={{
            listStyle: 'none',
            margin: 0,
            padding: '4px',
            position: 'absolute',
            top: '100%',
            left: 0,
            right: 0,
            zIndex: 10,
            borderRadius: 'var(--radius)',
            border: '1px solid var(--color-border)',
            background: 'var(--color-surface)',
          }}
        >
          {matches.map((card, index) => (
            <li
              key={card.name}
              id={`card-search-option-${index}`}
              role="option"
              aria-selected={index === activeIndex}
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => choose(card.name)}
              onMouseEnter={() => {
                setActiveIndex(index);
                setHoveredName(card.name);
              }}
              onMouseLeave={() => setHoveredName(null)}
              style={{
                padding: '6px 8px',
                borderRadius: '4px',
                cursor: 'pointer',
                background: index === activeIndex ? 'var(--color-bg-secondary)' : 'transparent',
                display: 'flex',
                justifyContent: 'space-between',
                gap: '8px',
              }}
            >
              <span>{card.name}</span>
              <span style={{ color: 'var(--color-text-muted)', fontSize: '0.75rem' }}>
                {card.summary}
              </span>
            </li>
          ))}
        </ul>
      )}
      {hoveredName && <CardSearchPreview cardName={hoveredName} />}
    </div>
  );
}