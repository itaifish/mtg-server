import { useRef, useState, useCallback, Suspense } from 'react';
import { useTexture, Html } from '@react-three/drei';
import { useFrame, useThree } from '@react-three/fiber';
import { useSpring, animated } from '@react-spring/three';
import * as THREE from 'three';
import { cardWorldPositions } from './cardPositions';
import { useUiStore } from '@/stores/uiStore';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useTheme } from '@/theme';
import {
  CARD_WIDTH,
  CARD_HEIGHT,
  CARD_DEPTH,
  getCardColor,
} from '@/types/game3d';
import type { CardData } from '@/types/game3d';
import { useCardImage } from '@/hooks/useCardImage';
import { usePrefersReducedMotion } from '@/hooks/usePrefersReducedMotion';
import { useManaTap } from '@/components/game/GameInteractionContext';
import { isOpenTarget, isTargetSelected, showsLegalTargets, toggleTarget } from '@/components/game/targeting';
import { counterLabel } from '@/utils/counterLabel';

export interface Card3DCard extends CardData {
  isToken?: boolean;
  /** CR 708.2: a card on the battlefield face down. */
  isFaceDown?: boolean;
  summoningSick?: boolean;
}

interface Card3DProps {
  card: Card3DCard;
  position: [number, number, number];
  rotation?: [number, number, number];
  highlighted?: boolean;
  draggable?: boolean;
  onDrop?: (card: CardData, worldY: number, worldX: number) => void;
  onDrag?: (card: CardData, worldY: number, worldX: number) => void;
}

const DRAG_THRESHOLD_PX = 5;
const TAP_ROTATION_LERP = 0.12;
const ATTACK_SCOOT = 0.7;
export const TARGETED_BADGE = 'Targeted';
export const BLOCKING_BADGE = 'Blocking';
const GOLD_TEXT = 'var(--color-gold-text, var(--color-gold))';
const FACE_DOWN_BADGE = 'Face down';
const BADGE_BOTTOM_OFFSET = 0.28;

function CardFaceTexture({ url }: { url: string }) {
  const texture = useTexture(url);
  return (
    <mesh position={[0, 0, CARD_DEPTH / 2 + 0.005]}>
      <planeGeometry args={[CARD_WIDTH * 0.95, CARD_HEIGHT * 0.95]} />
      <meshBasicMaterial map={texture} transparent polygonOffset polygonOffsetFactor={-1} />
    </mesh>
  );
}

function CardBackTexture() {
  const texture = useTexture('/card_back.png');
  return (
    <mesh position={[0, 0, -(CARD_DEPTH / 2 + 0.005)]} rotation={[0, Math.PI, 0]}>
      <planeGeometry args={[CARD_WIDTH * 0.95, CARD_HEIGHT * 0.95]} />
      <meshBasicMaterial map={texture} polygonOffset polygonOffsetFactor={-1} />
    </mesh>
  );
}

function PlayableGlow({ color, margin = 0.14 }: { color: string; margin?: number }) {
  const meshRef = useRef<THREE.Mesh>(null);
  const reducedMotion = usePrefersReducedMotion();
  useFrame((state) => {
    if (reducedMotion || !meshRef.current || !state?.clock) return;
    const t = state.clock.getElapsedTime();
    const pulse = 0.4 + Math.sin(t * 3) * 0.2;
    (meshRef.current.material as THREE.MeshBasicMaterial).opacity = pulse;
    meshRef.current.scale.setScalar(1 + Math.sin(t * 2) * 0.03);
  });
  return (
    <mesh ref={meshRef} position={[0, 0, -CARD_DEPTH]}>
      <planeGeometry args={[CARD_WIDTH + margin, CARD_HEIGHT + margin]} />
      <meshBasicMaterial color={color} transparent opacity={0.4} />
    </mesh>
  );
}

interface Badge {
  label: string;
  color: string;
}

function CardBadges({ badges }: { badges: Badge[] }) {
  if (badges.length === 0) return null;

  return (
    <Html
      position={[0, -CARD_HEIGHT / 2 + BADGE_BOTTOM_OFFSET, CARD_DEPTH / 2 + 0.02]}
      center
      style={{ pointerEvents: 'none' }}
      zIndexRange={[2, 0]}
    >
      <div style={{ display: 'flex', gap: 3, flexWrap: 'wrap', justifyContent: 'center', maxWidth: 120 }}>
        {badges.map((badge) => (
          <span
            key={badge.label}
            style={{
              background: 'var(--color-surface)',
              color: badge.color,
              borderRadius: '8px',
              padding: '1px 5px',
              fontSize: '10px',
              fontWeight: 700,
              whiteSpace: 'nowrap',
              border: `1px solid ${badge.color}`,
            }}
          >
            {badge.label}
          </span>
        ))}
      </div>
    </Html>
  );
}

export function Card3D({
  card,
  position,
  rotation = [0, 0, 0],
  highlighted = false,
  draggable = false,
  onDrop,
  onDrag,
}: Card3DProps) {
  const groupRef = useRef<THREE.Group>(null);
  const meshRef = useRef<THREE.Mesh>(null);
  const [hovered, setHovered] = useState(false);
  const [dragOffset, setDragOffset] = useState<[number, number, number] | null>(null);
  const isDragging = dragOffset !== null;
  const selectedObjectId = useUiStore((s) => s.selectedObjectId);
  const selectObject = useUiStore((s) => s.selectObject);
  const targetingMode = useUiStore((s) => s.targetingMode);
  const addTarget = useUiStore((s) => s.addTarget);
  const removeTarget = useUiStore((s) => s.removeTarget);
  const asTarget = { object: { objectId: card.objectId } };
  const showsTargets = showsLegalTargets(targetingMode);
  const isOpen = isOpenTarget(targetingMode, asTarget);
  const isChosenTarget = targetingMode !== null && isTargetSelected(targetingMode.selectedTargets, asTarget);
  const isDeclaredAttacker = useUiStore((s) => s.declaredAttackerIds.has(card.objectId));
  const isCombatAttacker = useGameStore(
    (s) => s.gameState?.combat?.attackers?.some((a) => a.objectId === card.objectId) ?? false,
  );
  const showAttackerGlow = isDeclaredAttacker || isCombatAttacker;
  const isCombatBlocker = useGameStore(
    (s) => s.gameState?.combat?.blockers?.some((blocker) => blocker.objectId === card.objectId) ?? false,
  );
  const combatSelectionMode = useUiStore((s) => s.combatSelectionMode);
  const isEligibleAttacker = useUiStore((s) => s.eligibleAttackerIds.has(card.objectId));
  const myPlayerId = useLobbyStore((s) => s.playerId);
  const isMine = card.controller != null && card.controller === myPlayerId;
  const isIneligibleAttacker =
    combatSelectionMode === 'attackers' && isMine && card.cardType === 'creature' && !isEligibleAttacker;
  const deselectObject = useUiStore((s) => s.deselectObject);
  const hoverObject = useUiStore((s) => s.hoverObject);
  const unhoverObject = useUiStore((s) => s.unhoverObject);
  const startDrag = useUiStore((s) => s.startDrag);
  const endDrag = useUiStore((s) => s.endDrag);
  const tapMana = useManaTap();
  const { theme } = useTheme();
  const { scene } = theme;
  const { camera, gl } = useThree();

  const imageUrl = useCardImage(card.oracleId || undefined);

  const dragStartPointer = useRef<{ x: number; y: number } | null>(null);
  const dragGrabOffset = useRef<{ x: number; y: number }>({ x: 0, y: 0 });
  const didDrag = useRef(false);
  const dragPlane = useRef(new THREE.Plane(new THREE.Vector3(0, 0, 1), 0));
  const raycaster = useRef(new THREE.Raycaster());

  const pointerToWorld = useCallback((clientX: number, clientY: number): THREE.Vector3 => {
    const rect = gl.domElement.getBoundingClientRect();
    const ndc = new THREE.Vector2(
      ((clientX - rect.left) / rect.width) * 2 - 1,
      -((clientY - rect.top) / rect.height) * 2 + 1,
    );
    raycaster.current.setFromCamera(ndc, camera);
    const hit = new THREE.Vector3();
    raycaster.current.ray.intersectPlane(dragPlane.current, hit);
    return hit;
  }, [camera, gl]);

  const handlePointerDown = useCallback((e: THREE.Event) => {
    if (!draggable) return;
    const evt = e as unknown as { stopPropagation: () => void; nativeEvent: PointerEvent; target: Element };
    evt.stopPropagation();
    (evt.target as Element).setPointerCapture(evt.nativeEvent.pointerId);
    dragStartPointer.current = { x: evt.nativeEvent.clientX, y: evt.nativeEvent.clientY };
    didDrag.current = false;
    const groupWorld = new THREE.Vector3();
    if (groupRef.current) groupRef.current.getWorldPosition(groupWorld);
    const camDir = new THREE.Vector3();
    camera.getWorldDirection(camDir);
    dragPlane.current.setFromNormalAndCoplanarPoint(camDir.negate(), groupWorld);
  }, [draggable, camera]);

  const handlePointerMove = useCallback((e: THREE.Event) => {
    if (!dragStartPointer.current) return;
    const evt = e as unknown as { stopPropagation: () => void; nativeEvent: PointerEvent };
    evt.stopPropagation();
    const dx = evt.nativeEvent.clientX - dragStartPointer.current.x;
    const dy = evt.nativeEvent.clientY - dragStartPointer.current.y;
    if (!didDrag.current && Math.sqrt(dx * dx + dy * dy) < DRAG_THRESHOLD_PX) return;
    if (!didDrag.current) {
      didDrag.current = true;
      startDrag(card.objectId);
      const startWorld = pointerToWorld(evt.nativeEvent.clientX, evt.nativeEvent.clientY);
      const groupWorld = new THREE.Vector3();
      if (groupRef.current) groupRef.current.getWorldPosition(groupWorld);
      dragGrabOffset.current = { x: startWorld.x - groupWorld.x, y: startWorld.y - groupWorld.y };
    }
    const world = pointerToWorld(evt.nativeEvent.clientX, evt.nativeEvent.clientY);
    const localHit = groupRef.current
      ? groupRef.current.worldToLocal(world.clone())
      : world;
    const localGrab = groupRef.current
      ? groupRef.current.worldToLocal(
          new THREE.Vector3(dragGrabOffset.current.x, dragGrabOffset.current.y, 0)
            .add(new THREE.Vector3().copy(groupRef.current.getWorldPosition(new THREE.Vector3()))),
        )
      : new THREE.Vector3();
    setDragOffset([
      localHit.x - localGrab.x,
      localHit.y - localGrab.y,
      0,
    ]);
    if (onDrag) {
      const worldHit = pointerToWorld(evt.nativeEvent.clientX, evt.nativeEvent.clientY);
      onDrag(card, worldHit.y, worldHit.x);
    }
  }, [card, pointerToWorld, startDrag, onDrag]);

  const handlePointerUp = useCallback((e: THREE.Event) => {
    if (!dragStartPointer.current) return;
    const evt = e as unknown as { stopPropagation: () => void; nativeEvent: PointerEvent; target: Element };
    evt.stopPropagation();
    (evt.target as Element).releasePointerCapture(evt.nativeEvent.pointerId);
    if (didDrag.current && onDrop) {
      const rect = gl.domElement.getBoundingClientRect();
      const ndc = new THREE.Vector2(
        ((evt.nativeEvent.clientX - rect.left) / rect.width) * 2 - 1,
        -((evt.nativeEvent.clientY - rect.top) / rect.height) * 2 + 1,
      );
      const dropRay = new THREE.Raycaster();
      dropRay.setFromCamera(ndc, camera);
      const tablePlane = new THREE.Plane(new THREE.Vector3(0, 0, 1), 0);
      const tableHit = new THREE.Vector3();
      dropRay.ray.intersectPlane(tablePlane, tableHit);
      onDrop(card, tableHit.y, tableHit.x);
    }
    dragStartPointer.current = null;
    didDrag.current = false;
    setDragOffset(null);
    endDrag();
  }, [card, endDrag, onDrop, camera, gl]);

  const selected = selectedObjectId === card.objectId;
  const faceColor = getCardColor(card.color, scene);
  const scootY = showAttackerGlow ? (isMine ? ATTACK_SCOOT : -ATTACK_SCOOT) : 0;

  const spring = useSpring({
    scale: hovered && !isDragging ? 1.08 : 1,
    posX: isDragging ? dragOffset![0] : 0,
    posY: isDragging ? dragOffset![1] : scootY + (hovered ? 0.15 : 0),
    posZ: isDragging ? dragOffset![2] + 1 : 0,
    config: isDragging
      ? { tension: 300, friction: 30 }
      : { tension: 200, friction: 40, clamp: true },
  });

  const reducedMotion = usePrefersReducedMotion();
  const targetRotZ = useRef(rotation[2]);
  targetRotZ.current = rotation[2];

  useFrame(() => {
    if (!meshRef.current) return;
    const parent = meshRef.current.parent;
    if (parent) {
      parent.rotation.z = reducedMotion
        ? targetRotZ.current
        : THREE.MathUtils.lerp(parent.rotation.z, targetRotZ.current, TAP_ROTATION_LERP);
    }
    if (groupRef.current?.getWorldPosition) {
      const pos = new THREE.Vector3();
      groupRef.current.getWorldPosition(pos);
      cardWorldPositions.set(card.objectId, pos);
    }
  });

  const handleClick = (e: THREE.Event) => {
    (e as unknown as { stopPropagation: () => void }).stopPropagation();
    if (didDrag.current) return;
    if (targetingMode) {
      toggleTarget(targetingMode, asTarget, addTarget, removeTarget);
      return;
    }
    if (useUiStore.getState().manaAbilityIds.has(card.objectId)) {
      tapMana(card.objectId);
      return;
    }
    const ui = useUiStore.getState();
    if (ui.combatSelectionMode === 'attackers' && ui.eligibleAttackerIds.has(card.objectId)) {
      ui.toggleDeclaredAttacker(card.objectId);
      return;
    }
    if (selected) {
      deselectObject();
    } else {
      selectObject(card.objectId);
    }
  };

  const handlePointerOver = (e: THREE.Event) => {
    (e as unknown as { stopPropagation: () => void }).stopPropagation();
    setHovered(true);
    hoverObject(card.objectId);
    if (showsTargets) {
      document.body.style.cursor = isOpen || isChosenTarget ? 'pointer' : 'not-allowed';
    } else if (isIneligibleAttacker) {
      document.body.style.cursor = 'not-allowed';
    } else if (combatSelectionMode === 'attackers' && isEligibleAttacker) {
      document.body.style.cursor = 'pointer';
    }
  };

  const handlePointerOut = () => {
    setHovered(false);
    unhoverObject();
    document.body.style.cursor = 'auto';
  };

  const badges: Badge[] = [];
  if (card.isToken) badges.push({ label: 'Token', color: 'var(--color-text-muted)' });
  if (card.isFaceDown) badges.push({ label: FACE_DOWN_BADGE, color: 'var(--color-text-muted)' });
  if (card.tapped) badges.push({ label: 'Tapped', color: '#f0c040' });
  if (card.summoningSick) badges.push({ label: 'Summoning sick', color: '#f09040' });
  if (showAttackerGlow) badges.push({ label: 'Attacking', color: 'var(--color-danger-text, var(--color-danger))' });
  if (isCombatBlocker) badges.push({ label: BLOCKING_BADGE, color: 'var(--color-text)' });
  if (isChosenTarget) badges.push({ label: TARGETED_BADGE, color: GOLD_TEXT });
  for (const counter of card.counters ?? []) {
    const label = counterLabel(counter.counterType, counter.count);
    if (label) badges.push({ label, color: GOLD_TEXT });
  }

  return (
    <group ref={groupRef} position={position} rotation={[rotation[0], rotation[1], 0]}>
      <animated.group scale={spring.scale} position-x={spring.posX} position-y={spring.posY} position-z={spring.posZ}>
        <mesh
          ref={meshRef}
          onClick={handleClick}
          onPointerOver={handlePointerOver}
          onPointerOut={handlePointerOut}
          onPointerDown={handlePointerDown}
          onPointerMove={handlePointerMove}
          onPointerUp={handlePointerUp}
        >
          <boxGeometry args={[CARD_WIDTH, CARD_HEIGHT, CARD_DEPTH]} />
          <meshBasicMaterial color={faceColor} attach="material-0" />
          <meshBasicMaterial color={faceColor} attach="material-1" />
          <meshBasicMaterial color={faceColor} attach="material-2" />
          <meshBasicMaterial color={faceColor} attach="material-3" />
          <meshBasicMaterial color={faceColor} attach="material-4" />
          <meshBasicMaterial color={faceColor} attach="material-5" />
        </mesh>

        {showAttackerGlow && <PlayableGlow color="#ff2d2d" margin={0.4} />}
        {(showsTargets ? isOpen : highlighted) && !selected && !showAttackerGlow && <PlayableGlow color={scene.cardHighlight} />}
        {(selected || isChosenTarget) && !showAttackerGlow && <PlayableGlow color={scene.cardGlowSelected} />}

        {imageUrl && (
          <Suspense fallback={null}>
            <CardFaceTexture url={imageUrl} />
          </Suspense>
        )}

        <Suspense fallback={null}>
          <CardBackTexture />
        </Suspense>

        <CardBadges badges={badges} />
      </animated.group>
    </group>
  );
}