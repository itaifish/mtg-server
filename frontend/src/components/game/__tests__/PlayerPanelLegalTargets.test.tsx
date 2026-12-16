import { beforeEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { LEGAL_TARGET_LABEL, PlayerPanel } from '../PlayerPanel';
import { useUiStore } from '@/stores/uiStore';
import { objectTarget, playerTarget } from '@/types/actions';
import type { SpellTarget } from '@/types/actions';
import { LegalActionType } from '@/types/enums';
import type { PlayerInfo } from '@/types/models';

const ALICE = 'p1';
const BOB = 'p2';
const A_CREATURE = 31;

function player(playerId: string, name: string): PlayerInfo {
  return { playerId, name, lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 };
}

function target(legalTargets?: SpellTarget[][]) {
  useUiStore.getState().enterTargetingMode({
    actionType: LegalActionType.CAST_SPELL,
    requiredTargets: 1,
    legalTargets,
  });
}

function renderPlayers() {
  render(
    <>
      <PlayerPanel player={player(ALICE, 'Alice')} isActive />
      <PlayerPanel player={player(BOB, 'Bob')} isActive={false} />
    </>,
  );
}

const panelOf = (name: RegExp) => screen.getByRole('group', { name });
const chosen = () => useUiStore.getState().targetingMode?.selectedTargets;

describe('PlayerPanel with the server\'s legal targets', () => {
  beforeEach(() => {
    useUiStore.getState().reset();
  });

  it('marks the player the server lists and not the other one', () => {
    target([[playerTarget(BOB), objectTarget(A_CREATURE)]]);

    renderPlayers();

    expect(panelOf(/^Bob, legal target$/)).toHaveTextContent(LEGAL_TARGET_LABEL);
    expect(panelOf(/^Bob/).style.cursor).toBe('pointer');
    expect(panelOf(/^Alice, active player$/)).not.toHaveTextContent(LEGAL_TARGET_LABEL);
    expect(panelOf(/^Alice/).style.cursor).toBe('not-allowed');
  });

  it('targets a listed player on a click', async () => {
    target([[playerTarget(BOB)]]);
    renderPlayers();

    await userEvent.click(panelOf(/^Bob/));

    expect(chosen()).toEqual([playerTarget(BOB)]);
    expect(panelOf(/^Bob, targeted$/)).not.toHaveTextContent(LEGAL_TARGET_LABEL);
  });

  it('ignores a click on a player the server does not list', async () => {
    target([[playerTarget(BOB)]]);
    renderPlayers();

    await userEvent.click(panelOf(/^Alice/));

    expect(chosen()).toEqual([]);
  });

  it('takes the target back on a second click', async () => {
    target([[playerTarget(BOB)]]);
    renderPlayers();

    await userEvent.click(panelOf(/^Bob/));
    await userEvent.click(panelOf(/^Bob/));

    expect(chosen()).toEqual([]);
  });

  it('marks nobody and takes every click for a server that sends no list', async () => {
    target();
    renderPlayers();

    expect(screen.queryByText(LEGAL_TARGET_LABEL)).not.toBeInTheDocument();
    await userEvent.click(panelOf(/^Alice/));

    expect(chosen()).toEqual([playerTarget(ALICE)]);
  });

  it('marks nobody outside a targeting step', () => {
    renderPlayers();

    expect(screen.queryByText(LEGAL_TARGET_LABEL)).not.toBeInTheDocument();
    expect(panelOf(/^Bob$/).style.cursor).toBe('default');
  });
});
