import { useTexture } from '@react-three/drei';
import { CARD_WIDTH, CARD_HEIGHT, CARD_DEPTH } from '@/types/game3d';
import { useUiStore } from '@/stores/uiStore';

export type HandSeat = 'far' | 'near';

interface OpponentHandZoneProps {
  cardCount: number;
  /** The side of the table the hand is held on. A viewer with no seat sees both hands face down. */
  seat?: HandSeat;
}

const HAND_DISTANCE = 7;
const HAND_HEIGHT = 2.5;

/** Where each seat holds its hand, and the turn that points the cards at that seat. */
const SEAT_PLACEMENT = {
  far: { y: HAND_DISTANCE, turn: Math.PI, fan: 1 },
  near: { y: -HAND_DISTANCE, turn: 0, fan: -1 },
} as const satisfies Record<HandSeat, { y: number; turn: number; fan: number }>;

function CardBack() {
  const texture = useTexture('/card_back.png');
  return (
    <mesh position={[0, 0, CARD_DEPTH / 2 + 0.005]}>
      <planeGeometry args={[CARD_WIDTH * 0.95, CARD_HEIGHT * 0.95]} />
      <meshBasicMaterial map={texture} polygonOffset polygonOffsetFactor={-1} />
    </mesh>
  );
}

export function OpponentHandZone({ cardCount, seat = 'far' }: OpponentHandZoneProps) {
  const cameraPosition = useUiStore((s) => s.cameraPosition);
  if (cardCount === 0) return null;

  const spread = Math.min(cardCount * 0.8, 5);
  const placement = SEAT_PLACEMENT[seat];

  return (
    <group position={[0, placement.y, HAND_HEIGHT]} rotation={[cameraPosition === 'topdown' ? 0 : Math.atan2(8, 10), 0, placement.turn]}>
      {Array.from({ length: cardCount }, (_, i) => {
        const t = cardCount > 1 ? (i / (cardCount - 1)) * 2 - 1 : 0;
        const x = t * (spread / 2);
        return (
          <group key={i} position={[x, placement.fan * Math.abs(t) * 0.15, i * 0.03]} rotation={[0, 0, t * 0.08]}>
            <mesh>
              <boxGeometry args={[CARD_WIDTH, CARD_HEIGHT, CARD_DEPTH]} />
              <meshBasicMaterial color="#1a0033" />
            </mesh>
            <CardBack />
          </group>
        );
      })}
    </group>
  );
}
