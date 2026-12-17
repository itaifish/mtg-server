import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import type { CardData } from '@/types/game3d';

vi.mock('@react-three/fiber', () => ({
  useFrame: (cb: () => void) => cb(),
  useThree: () => ({
    camera: { position: { set: vi.fn() } },
    gl: { domElement: { getBoundingClientRect: () => ({ left: 0, top: 0, width: 800, height: 600 }) } },
  }),
}));

vi.mock('@react-three/drei', () => ({
  Text: ({ children }: { children: React.ReactNode }) => <span>{children}</span>,
  Html: ({ children }: { children: React.ReactNode }) => <div>{children}</div>,
  useTexture: () => null,
}));

vi.mock('@react-spring/three', () => ({
  useSpring: (props: Record<string, unknown>) => {
    const result: Record<string, unknown> = {};
    for (const key of Object.keys(props)) {
      if (key !== 'config') result[key] = props[key];
    }
    return result;
  },
  animated: {
    group: ({ children, ...props }: Record<string, unknown>) => <div {...props}>{children as React.ReactNode}</div>,
  },
}));

vi.mock('@/theme', async () => {
  const { defaultTheme } = await import('@/theme/defaultTheme');
  return {
    useTheme: () => ({ theme: defaultTheme, setTheme: vi.fn(), availableThemes: [defaultTheme] }),
    ThemeProvider: ({ children }: { children: React.ReactNode }) => <>{children}</>,
    defaultTheme,
  };
});

import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import type { GetGameStateResponse } from '@/types/api';
import { BLOCKING_BADGE, Card3D } from '../Card3D';

const BEARS = 2;
const GOBLIN = 1;
const bears: CardData = { objectId: BEARS, name: 'Grizzly Bears', cardType: 'creature', color: 'green', power: 2, toughness: 2 };

function setBlockers(blockers: { objectId: number; blockingId: number }[]) {
  useGameStore.setState({
    gameState: { combat: { attackers: [{ objectId: GOBLIN, targetPlayerId: 'p1' }], blockers } } as GetGameStateResponse,
  });
}

describe('Card3D blocking badge (WCAG 1.4.1)', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
  });

  it('writes Blocking on a creature that blocks', () => {
    setBlockers([{ objectId: BEARS, blockingId: GOBLIN }]);
    render(<Card3D card={bears} position={[0, 0, 0]} />);

    expect(screen.getByText(BLOCKING_BADGE)).toBeInTheDocument();
  });

  it('leaves the badge off a creature that does not block', () => {
    setBlockers([]);
    render(<Card3D card={bears} position={[0, 0, 0]} />);

    expect(screen.queryByText(BLOCKING_BADGE)).not.toBeInTheDocument();
  });
});
