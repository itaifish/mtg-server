import { useState } from 'react';
import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useOverlayFocus, AUTOFOCUS_ATTRIBUTE, FOCUS_HOME_ATTRIBUTE } from '../useOverlayFocus';
import { Modal } from '@/components/shared';

function Dialog({ stage, onClose }: { stage: string; onClose: () => void }) {
  const ref = useOverlayFocus<HTMLDivElement>({ active: true, stage });
  return (
    <div
      ref={ref}
      role="dialog"
      aria-label="Test dialog"
      tabIndex={-1}
      onKeyDown={(event) => { if (event.key === 'Escape') onClose(); }}
    >
      <p>Stage {stage}</p>
      <button type="button" {...{ [AUTOFOCUS_ATTRIBUTE]: '' }} onClick={onClose}>First</button>
      <button type="button">Second</button>
    </div>
  );
}

function Harness() {
  const [stage, setStage] = useState('one');
  const [open, setOpen] = useState(false);
  return (
    <div>
      <button type="button" {...{ [FOCUS_HOME_ATTRIBUTE]: '' }} onClick={() => setOpen(true)}>Open</button>
      {open && <Dialog stage={stage} onClose={() => setOpen(false)} />}
      <button type="button" onClick={() => setStage('two')}>Next stage</button>
    </div>
  );
}

describe('useOverlayFocus', () => {
  it('moves focus into a dialog when it opens and returns it to the opener on close', async () => {
    render(<Harness />);
    await userEvent.click(screen.getByRole('button', { name: 'Open' }));
    expect(screen.getByRole('button', { name: 'First' })).toHaveFocus();

    await userEvent.click(screen.getByRole('button', { name: 'Second' }));
    await userEvent.keyboard('{Escape}');
    expect(screen.getByRole('button', { name: 'Open' })).toHaveFocus();
  });

  it('moves focus to the first control when the focused control is replaced', async () => {
    function Swapping() {
      const [stage, setStage] = useState<'one' | 'two'>('one');
      const ref = useOverlayFocus<HTMLDivElement>({ active: true, stage });
      return (
        <div>
          <div ref={ref} role="dialog" aria-label="Test dialog" tabIndex={-1}>
            {stage === 'one'
              ? <button key="one" type="button" onClick={() => setStage('two')}>Only on stage one</button>
              : <button key="two" type="button">Only on stage two</button>}
          </div>
        </div>
      );
    }
    render(<Swapping />);
    await userEvent.click(screen.getByRole('button', { name: 'Only on stage one' }));
    expect(screen.getByRole('button', { name: 'Only on stage two' })).toHaveFocus();
  });

  it('returns focus to the documented home when the opener is gone', async () => {
    function WithHome({ removeOpener }: { removeOpener: boolean }) {
      const [open, setOpen] = useState(true);
      const ref = useOverlayFocus<HTMLDivElement>({ active: open });
      return (
        <div>
          {!removeOpener && <button type="button" onClick={() => setOpen(true)}>Opener</button>}
          <button type="button" {...{ [FOCUS_HOME_ATTRIBUTE]: '' }}>Home</button>
          {open && (
            <div ref={ref} role="dialog" aria-label="Test dialog" tabIndex={-1}>
              <button type="button" onClick={() => setOpen(false)}>Close</button>
            </div>
          )}
        </div>
      );
    }
    const { rerender } = render(<WithHome removeOpener={false} />);
    rerender(<WithHome removeOpener />);
    await userEvent.click(screen.getByRole('button', { name: 'Close' }));
    expect(screen.getByRole('button', { name: 'Home' })).toHaveFocus();
  });
});

describe('Modal focus', () => {
  it('starts focus inside the panel, keeps Tab inside it, and closes on Escape', async () => {
    const onClose = vi.fn();
    render(
      <div>
        <Modal title="Test" onClose={onClose}>
          <button type="button">First action</button>
          <button type="button">Last action</button>
        </Modal>
        <button type="button">Behind the modal</button>
      </div>,
    );

    expect(screen.getByRole('button', { name: 'Close' })).toHaveFocus();
    await userEvent.tab();
    expect(screen.getByRole('button', { name: 'First action' })).toHaveFocus();
    await userEvent.tab();
    expect(screen.getByRole('button', { name: 'Last action' })).toHaveFocus();
    await userEvent.tab();
    expect(screen.getByRole('button', { name: 'Close' })).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(screen.getByRole('button', { name: 'Last action' })).toHaveFocus();

    await userEvent.keyboard('{Escape}');
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('closes on the overlay but not on the panel', async () => {
    const onClose = vi.fn();
    render(
      <Modal title="Test" onClose={onClose}>
        <p>Panel text</p>
      </Modal>,
    );
    await userEvent.click(screen.getByText('Panel text'));
    expect(onClose).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole('dialog'));
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
