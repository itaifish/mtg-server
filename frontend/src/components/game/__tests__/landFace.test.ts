import { describe, expect, it } from 'vitest';
import type { CardFace } from '@/types/api';
import { landFaceName } from '../landFace';

function face(name: string, typeLine: string): CardFace {
  return { name, typeLine, oracleText: '', manaCost: '', colors: [] };
}

describe('landFaceName', () => {
  it('names the land face of a spell with a land on its back', () => {
    const faces = [face('Hydroelectric Specimen', 'Creature — Weird'), face('Hydroelectric Laboratory', 'Land')];
    expect(landFaceName('Hydroelectric Specimen', faces)).toBe('Hydroelectric Laboratory');
  });

  it('finds no other face for a plain land', () => {
    expect(landFaceName('Plains', [])).toBeUndefined();
    expect(landFaceName('Plains', undefined)).toBeUndefined();
  });

  it('finds no land face for a double-faced spell with no land side', () => {
    const faces = [face('Wear', 'Instant'), face('Tear', 'Instant')];
    expect(landFaceName('Wear // Tear', faces)).toBeUndefined();
  });
});
