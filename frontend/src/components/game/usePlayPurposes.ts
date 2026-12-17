import { useContext, useMemo } from 'react';
import { ApiClientContext } from '@/api/apiClientContext';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import type { PurposeOf } from '@/utils/affordability';
import { playPurposeOf, purposeCardNames } from './castPurpose';
import { useCardOracles } from './useCardOracles';

export interface PlayPurposes {
  purposeOf: PurposeOf;
  ready: boolean;
}

/**
 * CR 106.6: what the mana for each play in the legal actions is spent on.
 * The card text is fetched only while the player has restricted mana or a
 * mana ability that adds it.
 */
export function usePlayPurposes(): PlayPurposes {
  const gameState = useGameStore((s) => s.gameState);
  const legalActions = useGameStore((s) => s.legalActions);
  const playerId = useLobbyStore((s) => s.playerId);
  const client = useContext(ApiClientContext);
  const names = useMemo(
    () => purposeCardNames(gameState, legalActions, playerId),
    [gameState, legalActions, playerId],
  );
  const oracles = useCardOracles(names);
  return useMemo(() => ({
    purposeOf: playPurposeOf(gameState, oracles),
    ready: client === null || names.every((name) => oracles.has(name)),
  }), [client, gameState, names, oracles]);
}
