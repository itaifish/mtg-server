import { useRef } from 'react';
import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { hasOpenDialog, shortcutFor, shortcutProps, useNumberShortcuts } from '../useNumberShortcuts';

function ShortcutPad({ onPick, blocked = () => false }: { onPick: (label: string) => void; blocked?: () => boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  useNumberShortcuts(ref, blocked);
  return (
    <div ref={ref}>
      {['One', 'Two', 'Three', 'Four', 'Five', 'Six', 'Seven', 'Eight', 'Nine', 'Ten'].map((label, index) => (
        <button key={label} type="button" onClick={() => onPick(label)} {...shortcutProps(index)}>
          {label}
        </button>
      ))}
      <input aria-label="Chat" />
    </div>
  );
}

describe('shortcutFor', () => {
  it('gives keys 1 to 9 to the first nine options and none to the rest', () => {
    expect(shortcutFor(0)).toBe('1');
    expect(shortcutFor(8)).toBe('9');
    expect(shortcutFor(9)).toBeUndefined();
    expect(shortcutFor(-1)).toBeUndefined();
  });
});

describe('useNumberShortcuts', () => {
  it('presses the control with the number key', () => {
    const onPick = vi.fn();
    render(<ShortcutPad onPick={onPick} />);

    fireEvent.keyDown(window, { key: '1' });
    expect(onPick).toHaveBeenLastCalledWith('One');
    fireEvent.keyDown(window, { key: '9' });
    expect(onPick).toHaveBeenLastCalledWith('Nine');
  });

  it('leaves keys past nine alone', () => {
    const onPick = vi.fn();
    render(<ShortcutPad onPick={onPick} />);

    fireEvent.keyDown(window, { key: '0' });
    expect(onPick).not.toHaveBeenCalled();
    expect(screen.getByRole('button', { name: 'Ten' })).not.toHaveAttribute('data-shortcut');
  });

  it('leaves the keys alone while typing in a field', async () => {
    const onPick = vi.fn();
    render(<ShortcutPad onPick={onPick} />);

    await userEvent.type(screen.getByRole('textbox', { name: 'Chat' }), '1');
    expect(onPick).not.toHaveBeenCalled();
  });

  it('leaves the keys alone when the caller blocks them', () => {
    const onPick = vi.fn();
    render(<ShortcutPad onPick={onPick} blocked={() => true} />);

    fireEvent.keyDown(window, { key: '1' });
    expect(onPick).not.toHaveBeenCalled();
  });
});

describe('hasOpenDialog', () => {
  it('sees any dialog on the page', () => {
    const { container } = render(<div><div role="dialog" aria-label="A question" /></div>);
    expect(hasOpenDialog()).toBe(true);
    container.remove();
    expect(hasOpenDialog()).toBe(false);
  });
});
