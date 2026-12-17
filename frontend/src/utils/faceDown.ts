import type { CardInfo, GetGameStateResponse, PermanentInfo } from '@/types/api';

/** CR 708.2a: a face-down permanent has no name, so the server sends this one. */
export const FACE_DOWN_NAME = 'Face-down creature';

const FACE_DOWN_LABEL_PREFIX = 'Face down: ';

type Identity = Pick<PermanentInfo, 'name' | 'oracleId'>;
type HiddenIdentity = Identity & Pick<PermanentInfo, 'controller' | 'faceDownCard'>;

export function isFaceDown(permanent: Identity): boolean {
  return permanent.name === FACE_DOWN_NAME;
}

/** A token has no card behind it, so it has no oracle id. A face-down card has none either while it is face down. */
export function isToken(permanent: Identity): boolean {
  return !isFaceDown(permanent) && (permanent.oracleId ?? '').trim() === '';
}

/** CR 708.5: the card behind a face-down permanent, for the player who controls it and nobody else. */
export function faceDownCardFor(permanent: HiddenIdentity, viewerId: string | null | undefined): CardInfo | undefined {
  if (!isFaceDown(permanent) || viewerId == null || permanent.controller !== viewerId) return undefined;
  return permanent.faceDownCard;
}

export function faceDownCardOf(
  state: GetGameStateResponse | null | undefined,
  objectId: number | null | undefined,
  viewerId: string | null | undefined,
): CardInfo | undefined {
  const permanent = state?.battlefield?.find((candidate) => candidate.objectId === objectId);
  return permanent && faceDownCardFor(permanent, viewerId);
}

export function faceDownLabel(card: Pick<CardInfo, 'name'>): string {
  return `${FACE_DOWN_LABEL_PREFIX}${card.name}`;
}
