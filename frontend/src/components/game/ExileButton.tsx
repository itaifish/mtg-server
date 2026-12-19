import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';

const EXILE_TITLE = 'Show the cards in exile';

/** CR 406.1, 400.1: exile is one zone that all players share, so the table has one button for it. */
export function ExileButton() {
  const count = useGameStore((s) => (s.gameState?.exile ?? []).length);
  const setViewingZone = useUiStore((s) => s.setViewingZone);
  return (
    <button
      type="button"
      title={EXILE_TITLE}
      onClick={() => setViewingZone('exile')}
      style={{
        background: 'var(--color-surface)', border: '1px solid var(--color-border)', borderRadius: 'var(--radius)',
        color: 'var(--color-text-muted)', cursor: 'pointer', fontSize: '0.8rem', padding: '2px 6px', minHeight: '32px',
      }}
    >
      Exile {count}
    </button>
  );
}
