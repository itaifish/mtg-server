import { describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/react';
import { SpectatorGraveyards } from '../SpectatorGraveyards';
import { SPECTATE_PAGE_HEADING } from '../SpectatePage';
import { headingLevels, skippedHeadingLevels } from '@/test/headingOutline';

const PLAYERS = [{ playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 7, librarySize: 50, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 }];

describe('spectator headings (WCAG 1.3.1)', () => {
  it('puts each graveyard one level under the page heading', () => {
    const { container } = render(
      <main>
        <h1>{SPECTATE_PAGE_HEADING}</h1>
        <SpectatorGraveyards players={PLAYERS} graveyards={[]} />
      </main>,
    );

    expect(screen.getByRole('heading', { name: "Alice's graveyard (0)", level: 2 })).toBeInTheDocument();
    expect(skippedHeadingLevels(headingLevels(container))).toEqual([]);
  });
});
