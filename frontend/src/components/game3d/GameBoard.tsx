import { useEffect } from 'react';
import { Canvas } from '@react-three/fiber';
import { Globals } from '@react-spring/three';
import { usePrefersReducedMotion } from '@/hooks/usePrefersReducedMotion';
import { useUiStore } from '@/stores/uiStore';
import { boardSeats } from './boardSeats';
import { CameraController } from './CameraController';
import { HandZone } from './zones/HandZone';
import { OpponentHandZone } from './zones/OpponentHandZone';
import { BattlefieldZone } from './zones/BattlefieldZone';
import { GraveyardZone } from './zones/GraveyardZone';
import { ExileZone } from './zones/ExileZone';
import { LibraryZone } from './zones/LibraryZone';
import { TableSurface } from './TableSurface';
import { mapGameStateToZones } from '@/types/game3d';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { showsSummoningSickness } from '@/utils/summoningSickness';
import { isFaceDown, isToken } from '@/utils/faceDown';

const BOARD_LABEL = 'Game table. Every play on it is also a button in the Actions list, and Table as text lists its cards.';

interface GameBoardProps {
  /** The accessible name of the table. A viewer with no seat has no Actions list to point to. */
  label?: string;
}

export function GameBoard({ label = BOARD_LABEL }: GameBoardProps = {}) {
  const deselectObject = useUiStore((s) => s.deselectObject);
  const reducedMotion = usePrefersReducedMotion();

  // With `skipAnimation`, every spring on the board jumps straight to its end value.
  useEffect(() => {
    Globals.assign({ skipAnimation: reducedMotion });
    return () => Globals.assign({ skipAnimation: false });
  }, [reducedMotion]);
  const gameState = useGameStore((s) => s.gameState);
  const playerId = useLobbyStore((s) => s.playerId);
  const seats = boardSeats(gameState?.players ?? [], playerId);
  const zones = gameState ? mapGameStateToZones(gameState, seats.nearPlayerId) : { hand: [], battlefield: [], graveyard: [], myGraveyard: [], opponentGraveyard: [], stack: [], exile: [] };
  const permanentById = new Map((gameState?.battlefield ?? []).map((permanent) => [permanent.objectId, permanent]));
  const battlefield = zones.battlefield.map((card) => {
    const permanent = permanentById.get(card.objectId);
    if (!permanent) return card;
    return {
      ...card,
      tapped: permanent.tapped,
      summoningSick: showsSummoningSickness(permanent),
      isToken: isToken(permanent),
      isFaceDown: isFaceDown(permanent),
    };
  });

  return (
    <Canvas
      role="img"
      aria-label={label}
      camera={{ fov: 45, position: [0, -13, 11], near: 0.01, far: 200 }}
      style={{ width: '100%', height: '100%' }}
      onPointerMissed={deselectObject}
    >
      <ambientLight intensity={1.5} />

      <TableSurface />

      <OpponentHandZone cardCount={seats.farHandSize} />
      <OpponentHandZone cardCount={seats.nearHiddenHandSize} seat="near" />
      <HandZone cards={zones.hand} />
      <BattlefieldZone cards={battlefield} playerId={seats.nearPlayerId} />
      <GraveyardZone cards={zones.myGraveyard} position={[9, -3.5, 0.1]} owner="mine" />
      <GraveyardZone cards={zones.opponentGraveyard} position={[-9, 3.5, 0.1]} owner="opponent" />
      <ExileZone cards={zones.exile} />

      {/* Libraries on the right side: mine near my hand, the opponent's near theirs */}
      <LibraryZone cardCount={seats.nearLibrarySize} position={[9, -6, 0.1]} drawTarget={[0, -7, 2.5]} />
      <LibraryZone cardCount={seats.farLibrarySize} position={[-9, 6, 0.1]} drawTarget={[0, 7, 2.5]} rotation={[0, 0, Math.PI]} />

      <CameraController />
    </Canvas>
  );
}
