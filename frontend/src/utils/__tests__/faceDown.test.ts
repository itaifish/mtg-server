import { describe, expect, it } from 'vitest';
import { FACE_DOWN_NAME, isFaceDown, isToken } from '../faceDown';

describe('face-down permanents and tokens', () => {
  it('does not call a face-down card a token, though it has no oracle id', () => {
    const faceDown = { name: FACE_DOWN_NAME, oracleId: '' };
    expect(isFaceDown(faceDown)).toBe(true);
    expect(isToken(faceDown)).toBe(false);
  });

  it('calls a permanent with no oracle id a token', () => {
    expect(isToken({ name: 'Food', oracleId: '' })).toBe(true);
    expect(isToken({ name: 'Treasure', oracleId: undefined as unknown as string })).toBe(true);
  });

  it('calls a card with an oracle id neither', () => {
    const goose = { name: 'Gilded Goose', oracleId: 'oracle-goose' };
    expect(isToken(goose)).toBe(false);
    expect(isFaceDown(goose)).toBe(false);
  });
});
