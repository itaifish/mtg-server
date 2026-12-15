import { describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/react';
import { ManaCost } from '../ManaCost';

describe('ManaCost', () => {
  it('draws each server-provided symbol without an external image', () => {
    const { container } = render(<ManaCost symbols={['{1}', '{R}', '{W/U}']} />);

    expect(screen.getByRole('img', { name: '{1}' })).toBeInTheDocument();
    expect(screen.getByRole('img', { name: '{R}' })).toBeInTheDocument();
    expect(screen.getByRole('img', { name: '{W/U}' })).toBeInTheDocument();
    expect(screen.getByLabelText('Mana cost: {1} {R} {W/U}')).toBeInTheDocument();
    expect(container.querySelector('img')).toBeNull();
  });

  it('renders nothing for an empty cost', () => {
    const { container } = render(<ManaCost symbols={[]} />);
    expect(container.innerHTML).toBe('');
  });
});