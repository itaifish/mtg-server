import { useId } from 'react';
import type { DecklistEntry } from '@/types/models';
import { DeckPicker } from './DeckPicker';
import { BOT_OPPONENT_TEXT, statusText, type BotOpponentStatus } from './botOpponent';

interface BotOpponentFieldProps {
  status: BotOpponentStatus;
  /** Whether the player asked for the bot. The option only counts while the server offers it. */
  enabled: boolean;
  onEnabledChange: (enabled: boolean) => void;
  onDeckPick: (decklist: DecklistEntry[], sideboard: DecklistEntry[]) => void;
  onDeckClear: () => void;
}

const STYLES = {
  field: { display: 'flex', flexDirection: 'column', gap: '8px', border: 'none', padding: 0, margin: 0 },
  checkboxRow: { display: 'flex', alignItems: 'center', gap: '8px' },
  status: { fontSize: '0.85rem', color: 'var(--color-text-muted)' },
} as const satisfies Record<string, React.CSSProperties>;

/** The lobby's choice to play the trained bot, and the deck the bot plays. */
export function BotOpponentField({ status, enabled, onEnabledChange, onDeckPick, onDeckClear }: BotOpponentFieldProps) {
  const checkboxId = useId();
  const statusId = useId();
  const offered = status.kind === 'available';
  const trainedDeckIds = offered ? status.trainedDeckIds : [];

  return (
    <fieldset style={STYLES.field}>
      <div style={STYLES.checkboxRow}>
        <input
          id={checkboxId}
          type="checkbox"
          checked={enabled && offered}
          disabled={!offered}
          aria-describedby={statusId}
          onChange={(e) => onEnabledChange(e.target.checked)}
        />
        <label htmlFor={checkboxId}>{BOT_OPPONENT_TEXT.checkboxLabel}</label>
      </div>
      <span id={statusId} role="status" style={STYLES.status}>{statusText(status)}</span>
      {enabled && offered && (
        <DeckPicker
          label={BOT_OPPONENT_TEXT.deckLabel}
          trainedDeckIds={trainedDeckIds}
          onSelect={(decklist, sideboard) => onDeckPick(decklist, sideboard)}
          onClear={onDeckClear}
        />
      )}
    </fieldset>
  );
}
