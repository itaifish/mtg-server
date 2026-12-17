import { useEffect, useState } from 'react';
import { useGameStore } from '@/stores/gameStore';
import type { StackEntryInfo } from '@/types/api';
import { nextAskingAbility } from './askingAbility';

export function useAskingAbility(): StackEntryInfo | null {
  const [ability, setAbility] = useState<StackEntryInfo | null>(null);

  useEffect(() => useGameStore.subscribe((state, previous) => {
    if (state.gameState === previous.gameState) return;
    setAbility((held) => nextAskingAbility(previous.gameState, state.gameState, held));
  }), []);

  return ability;
}
