import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { CastChoicesPanel } from '../CastChoicesPanel';

const MAX_X = 3;

function renderPanel(value: number) {
  const onXChange = vi.fn();
  const onContinue = vi.fn();
  render(
    <CastChoicesPanel
      cardName="Chalice of the Void"
      manaCost={['{X}', '{X}']}
      x={{ value, max: MAX_X }}
      onXChange={onXChange}
      onPhyrexianLifeChange={vi.fn()}
      onContinue={onContinue}
      onCancel={vi.fn()}
    />,
  );
  return { onXChange, onContinue, dialog: screen.getByRole('dialog') };
}

describe('CastChoicesPanel keys', () => {
  it('raises and lowers X with the arrow keys, within the limit', () => {
    const { onXChange, dialog } = renderPanel(MAX_X);
    fireEvent.keyDown(dialog, { key: 'ArrowUp' });
    fireEvent.keyDown(dialog, { key: 'ArrowDown' });
    expect(onXChange.mock.calls).toEqual([[MAX_X], [MAX_X - 1]]);
  });

  it('continues with Enter and explains the limit', () => {
    const { onContinue, dialog } = renderPanel(0);
    fireEvent.keyDown(dialog, { key: 'Enter' });
    expect(onContinue).toHaveBeenCalled();
    expect(screen.getByText(/pay for X up to 3/)).toBeInTheDocument();
  });

  it('takes focus so the keys work at once', () => {
    const { dialog } = renderPanel(0);
    expect(dialog).toHaveFocus();
  });
});
