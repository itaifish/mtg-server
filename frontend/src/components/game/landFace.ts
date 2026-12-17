import type { CardFace } from '@/types/api';

const LAND_TYPE = 'Land';

/**
 * CR 712.12: the land face a modal double-faced card enters with when it is
 * played as a land. Undefined when the card in hand is already a land.
 */
export function landFaceName(cardName: string, faces: readonly CardFace[] | undefined): string | undefined {
  return faces?.find((face) => face.name !== cardName && face.typeLine.includes(LAND_TYPE))?.name;
}
