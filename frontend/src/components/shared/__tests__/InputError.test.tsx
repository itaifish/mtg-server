import { describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/react';
import { Button, Input } from '..';

describe('shared controls', () => {
  it('ties an error to its field (WCAG 3.3.1)', () => {
    render(<Input label="Player Name" error="Enter a name." />);
    const field = screen.getByLabelText('Player Name');

    expect(field).toBeInvalid();
    expect(field).toHaveAccessibleDescription('Enter a name.');
  });

  it('leaves a field without an error unmarked', () => {
    render(<Input label="Player Name" />);
    const field = screen.getByLabelText('Player Name');

    expect(field).toBeValid();
    expect(field).not.toHaveAttribute('aria-describedby');
  });

  it('names the loading mark of a button (WCAG 4.1.2)', () => {
    render(<Button loading>Keep</Button>);
    expect(screen.getByRole('img', { name: 'Loading' })).toBeInTheDocument();
  });
});
