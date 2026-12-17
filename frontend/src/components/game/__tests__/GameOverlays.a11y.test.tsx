import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { CastChoicesPanel } from '../CastChoicesPanel';
import { GameOverOverlay } from '../GameOverOverlay';
import { ManaAbilityPicker } from '../ManaAbilityPicker';
import { ManaPoolDisplay, EMPTY_POOL } from '../ManaPoolDisplay';
import { PlayerClock } from '../clock/ChessClock';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { LegalActionType } from '@/types/enums';
import { axe } from '@/test/axe';
import { GAME_ID, IN_GAME, ME, STRAND } from './gameA11yFixtures';

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ activateManaAbility: vi.fn() }),
}));

const NO_MANA = { unrestricted: 0 };
const ONE_MINUTE_MS = 60000;

describe('game overlays', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
    useGameStore.setState({ gameState: IN_GAME });
  });

  it('has no serious or critical violations in the X and Phyrexian mana choices', async () => {
    const { baseElement } = render(
      <main>
        <CastChoicesPanel
          cardName="Walking Ballista"
          manaCost={['{X}', '{X}']}
          x={{ value: 1, max: 3 }}
          phyrexianLife={{ value: 1, max: 2, total: 2 }}
          onXChange={vi.fn()}
          onPhyrexianLifeChange={vi.fn()}
          onContinue={vi.fn()}
          onCancel={vi.fn()}
        />
      </main>,
    );
    expect(screen.getByRole('status', { name: 'X value' })).toHaveTextContent('1');
    expect(await axe(baseElement)).toHaveNoViolations();
  });

  it('names the mana ability picker and has no serious or critical violations', async () => {
    useUiStore.getState().setManaAbilityPicker({
      objectId: STRAND,
      abilities: [
        { actionType: LegalActionType.ACTIVATE_MANA_ABILITY, objectId: STRAND, abilityIndex: 0, manaProduced: { ...EMPTY_POOL, white: { unrestricted: 1 } } },
        { actionType: LegalActionType.ACTIVATE_MANA_ABILITY, objectId: STRAND, abilityIndex: 1, manaProduced: { ...EMPTY_POOL, blue: { unrestricted: 1 } } },
      ],
    });
    const { baseElement } = render(<main><ManaAbilityPicker /></main>);

    expect(screen.getByRole('group', { name: 'Mana abilities of Flooded Strand' })).toBeInTheDocument();
    expect(await axe(baseElement)).toHaveNoViolations();
  });

  it('has no serious or critical violations in the game over overlay', async () => {
    const { baseElement } = render(
      <MemoryRouter>
        <main>
          <GameOverOverlay players={[IN_GAME.players[0], { ...IN_GAME.players[1], lifeTotal: 0 }]} />
        </main>
      </MemoryRouter>,
    );
    expect(await axe(baseElement)).toHaveNoViolations();
  });

  it('has no serious or critical violations in a mana pool and a running clock', async () => {
    const { baseElement } = render(
      <main>
        <ManaPoolDisplay pool={{ white: { unrestricted: 1 }, blue: { unrestricted: 3 }, black: NO_MANA, red: NO_MANA, green: NO_MANA, colorless: NO_MANA }} />
        <PlayerClock name="Alice" remainingMillis={ONE_MINUTE_MS} running timedOut={false} />
      </main>,
    );
    expect(await axe(baseElement)).toHaveNoViolations();
  });
});
