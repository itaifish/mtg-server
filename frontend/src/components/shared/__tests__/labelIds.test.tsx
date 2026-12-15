import { describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/react';
import { Input } from '../Input';
import { Select } from '../Select';

const OPTIONS = [{ value: 'a', label: 'A' }];

describe('form labels', () => {
  it('points two inputs with the same label at different fields', () => {
    render(<><Input label="Player Name" /><Input label="Player Name" /></>);
    const [first, second] = screen.getAllByLabelText('Player Name');
    expect(first).not.toBe(second);
  });

  it('points two selects with the same label at different fields', () => {
    render(<><Select label="Deck" options={OPTIONS} /><Select label="Deck" options={OPTIONS} /></>);
    const [first, second] = screen.getAllByLabelText('Deck');
    expect(first).not.toBe(second);
  });
});
