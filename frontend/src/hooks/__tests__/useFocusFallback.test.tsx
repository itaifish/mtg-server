import { useState } from 'react';
import { describe, expect, it } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useFocusFallback } from '../useFocusFallback';
import { FOCUS_HOME_ATTRIBUTE } from '../useOverlayFocus';

function Page({ withHome }: { withHome: boolean }) {
  const [container, setContainer] = useState<HTMLDivElement | null>(null);
  const [played, setPlayed] = useState(false);
  const [lines, setLines] = useState(0);
  useFocusFallback(container);
  return (
    <div ref={setContainer} tabIndex={-1} data-testid="page">
      {withHome && <section aria-label="Actions" tabIndex={-1} {...{ [FOCUS_HOME_ATTRIBUTE]: '' }} />}
      {!played && <button type="button" onClick={() => setPlayed(true)}>Play Mountain</button>}
      <button type="button" onClick={() => setLines(lines + 1)}>Add a log line</button>
      <p>{lines} lines</p>
    </div>
  );
}

describe('useFocusFallback (WCAG 2.4.3)', () => {
  it('moves focus to the focus home when the focused button goes away', async () => {
    render(<Page withHome />);
    await userEvent.click(screen.getByRole('button', { name: 'Play Mountain' }));
    await waitFor(() => expect(screen.getByRole('region', { name: 'Actions' })).toHaveFocus());
  });

  it('moves focus to the container when the page has no focus home', async () => {
    render(<Page withHome={false} />);
    await userEvent.click(screen.getByRole('button', { name: 'Play Mountain' }));
    await waitFor(() => expect(screen.getByTestId('page')).toHaveFocus());
  });

  it('leaves focus alone when the player took it off a button that is still there', async () => {
    render(<Page withHome />);
    const addLine = screen.getByRole('button', { name: 'Add a log line' });
    await userEvent.click(addLine);
    addLine.blur();
    fireEvent.click(addLine);
    await waitFor(() => expect(screen.getByText('2 lines')).toBeInTheDocument());
    expect(document.body).toHaveFocus();
  });
});
