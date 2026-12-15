import { createContext, useContext } from 'react';
import type { ReactNode } from 'react';

interface GameInteractions {
  tapMana: (objectId: number) => void;
}

const GameInteractionContext = createContext<GameInteractions | null>(null);

interface GameInteractionProviderProps {
  tapMana: (objectId: number) => void;
  children: ReactNode;
}

/** Card clicks outside the React tree reach the game actions through this context. */
export function GameInteractionProvider({ tapMana, children }: GameInteractionProviderProps) {
  return (
    <GameInteractionContext.Provider value={{ tapMana }}>
      {children}
    </GameInteractionContext.Provider>
  );
}

export function useManaTap(): (objectId: number) => void {
  const interactions = useContext(GameInteractionContext);
  return interactions?.tapMana ?? (() => undefined);
}