import { beforeEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/react';
import { GameLogPanel } from '../GameLogPanel';
import { useUiStore } from '@/stores/uiStore';

describe('GameLogPanel at 200% zoom (WCAG 1.4.4)', () => {
  beforeEach(() => {
    useUiStore.setState({ showGameLog: true });
  });

  it('keeps the header at its full height when the panel is short, so the log lines never draw over it', () => {
    render(<GameLogPanel events={[{ sequence: 0, text: 'Alice played Mountain' }]} />);

    expect(screen.getByRole('button', { name: /game log/i })).toHaveStyle({ flexShrink: '0' });
  });
});
