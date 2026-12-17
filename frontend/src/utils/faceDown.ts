import type { PermanentInfo } from '@/types/api';

/** CR 708.2a: a face-down permanent has no name, so the server sends this one. */
export const FACE_DOWN_NAME = 'Face-down creature';

type Identity = Pick<PermanentInfo, 'name' | 'oracleId'>;

export function isFaceDown(permanent: Identity): boolean {
  return permanent.name === FACE_DOWN_NAME;
}

/** A token has no card behind it, so it has no oracle id. A face-down card has none either while it is face down. */
export function isToken(permanent: Identity): boolean {
  return !isFaceDown(permanent) && (permanent.oracleId ?? '').trim() === '';
}
