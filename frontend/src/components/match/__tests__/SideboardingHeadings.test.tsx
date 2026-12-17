import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { SideboardingScreen } from '../SideboardingScreen';
import { ALICE, sideboardingMatch } from './fixtures';
import { headingLevels, skippedHeadingLevels } from '@/test/headingOutline';

const GAME_PAGE_LEVEL = 1;

describe('SideboardingScreen headings (WCAG 1.3.1)', () => {
  it('nests the deck columns under the sideboarding heading, under the game page heading', () => {
    const { container } = render(
      <SideboardingScreen match={sideboardingMatch()} playerId={ALICE} onSubmitDeck={vi.fn()} onChoose={vi.fn()} />,
    );

    expect(screen.getByRole('heading', { name: 'Sideboarding for game 2', level: GAME_PAGE_LEVEL + 1 })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Main deck (60)', level: GAME_PAGE_LEVEL + 2 })).toBeInTheDocument();
    expect(skippedHeadingLevels(headingLevels(container), GAME_PAGE_LEVEL)).toEqual([]);
  });
});
