import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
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

import { useUiStore } from '@/stores/uiStore';
import { objectTarget } from '@/types/actions';
import type { SpellTarget } from '@/types/actions';
import { LegalActionType } from '@/types/enums';
import { defaultTheme } from '@/theme/defaultTheme';
import { Card3D, TARGETED_BADGE } from '../Card3D';

const GOBLIN = 1;
const BOGLE = 2;
const goblin: CardData = { objectId: GOBLIN, name: 'Goblin Guide', cardType: 'creature', color: 'red', power: 2, toughness: 2 };
const bogle: CardData = { objectId: BOGLE, name: 'Slippery Bogle', cardType: 'creature', color: 'green', power: 1, toughness: 1 };

function target(legalTargets?: SpellTarget[][]) {
  useUiStore.getState().enterTargetingMode({
    actionType: LegalActionType.CAST_SPELL,
    requiredTargets: 1,
    legalTargets,
  });
}

function renderCard(card: CardData, highlighted = false) {
  const { container } = render(<Card3D card={card} position={[0, 0, 0]} highlighted={highlighted} />);
  return container;
}

function click(container: HTMLElement) {
  fireEvent.click(container.querySelector('mesh')!, { stopPropagation: vi.fn() });
}

function hover(container: HTMLElement) {
  fireEvent.pointerOver(container.querySelector('mesh')!, { stopPropagation: vi.fn() });
}

/** The colors of the glow planes behind the card. The planes that carry a texture have no color. */
function glowColors(container: HTMLElement): string[] {
  return [...container.querySelectorAll('planegeometry')]
    .map((plane) => plane.parentElement?.querySelector('meshbasicmaterial')?.getAttribute('color'))
    .filter((color) => color != null);
}

const chosen = () => useUiStore.getState().targetingMode?.selectedTargets;
const { cardHighlight, cardGlowSelected } = defaultTheme.scene;

describe('Card3D with the server\'s legal targets', () => {
  beforeEach(() => {
    useUiStore.getState().reset();
    document.body.style.cursor = 'auto';
  });

  it('glows on a card the server lists and not on one it leaves out', () => {
    target([[objectTarget(GOBLIN)]]);

    expect(glowColors(renderCard(goblin))).toEqual([cardHighlight]);
    expect(glowColors(renderCard(bogle))).toEqual([]);
  });

  it('takes the glow off a card that is highlighted for another reason and is not a legal target', () => {
    target([[objectTarget(GOBLIN)]]);

    expect(glowColors(renderCard(bogle, true))).toEqual([]);
  });

  it('targets a listed card on a click and marks it', () => {
    target([[objectTarget(GOBLIN)]]);
    const container = renderCard(goblin);

    click(container);

    expect(chosen()).toEqual([objectTarget(GOBLIN)]);
    expect(screen.getByText(TARGETED_BADGE)).toBeInTheDocument();
    expect(glowColors(container)).toEqual([cardGlowSelected]);
  });

  it('ignores a click on a card the server does not list', () => {
    target([[objectTarget(GOBLIN)]]);

    click(renderCard(bogle));

    expect(chosen()).toEqual([]);
    expect(screen.queryByText(TARGETED_BADGE)).not.toBeInTheDocument();
  });

  it('shows on hover whether a click would choose the card', () => {
    target([[objectTarget(GOBLIN)]]);

    hover(renderCard(goblin));
    expect(document.body.style.cursor).toBe('pointer');

    hover(renderCard(bogle));
    expect(document.body.style.cursor).toBe('not-allowed');
  });

  it('keeps the highlight it was given and takes every click for a server that sends no list', () => {
    target();
    const container = renderCard(bogle, true);

    expect(glowColors(container)).toEqual([cardHighlight]);
    click(container);

    expect(chosen()).toEqual([objectTarget(BOGLE)]);
  });
});
