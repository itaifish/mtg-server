import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { CastChoicesPanel } from '../CastChoicesPanel';

function renderChoices() {
  const handlers = { onXChange: vi.fn(), onPhyrexianLifeChange: vi.fn(), onContinue: vi.fn(), onCancel: vi.fn() };
  render(<CastChoicesPanel cardName="Walking Ballista" manaCost={['{X}', '{X}']} x={{ value: 1, max: 3 }} {...handlers} />);
  return handlers;
}

describe('Enter in the cast choices (WCAG 3.2.2)', () => {
  it('presses only the button that has focus', async () => {
    const { onContinue, onCancel } = renderChoices();
    screen.getByRole('button', { name: 'Cancel' }).focus();
    await userEvent.keyboard('{Enter}');

    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(onContinue).not.toHaveBeenCalled();
  });

  it('changes X and does not continue when focus is on a stepper button', async () => {
    const { onContinue, onXChange } = renderChoices();
    screen.getByRole('button', { name: 'Increase X' }).focus();
    await userEvent.keyboard('{Enter}');

    expect(onXChange).toHaveBeenCalledWith(2);
    expect(onContinue).not.toHaveBeenCalled();
  });

  it('continues when focus is on the panel itself', async () => {
    const { onContinue } = renderChoices();
    expect(screen.getByRole('dialog', { name: 'Choices for Walking Ballista' })).toHaveFocus();
    await userEvent.keyboard('{Enter}');

    expect(onContinue).toHaveBeenCalledTimes(1);
  });
});
