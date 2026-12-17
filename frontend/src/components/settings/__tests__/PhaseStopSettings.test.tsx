import { beforeEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { PhaseStopSettings, PHASE_STOPS_LEGEND } from '../PhaseStopSettings';
import { useUiStore } from '@/stores/uiStore';
import { GamePhase } from '@/types/enums';
import { PHASE_ORDER } from '@/utils/phaseStops';

describe('PhaseStopSettings', () => {
  beforeEach(() => {
    localStorage.clear();
    useUiStore.setState({ phaseStops: [] });
  });

  it('lists a checkbox for every step and phase in a labeled group', () => {
    render(<PhaseStopSettings />);

    const group = screen.getByRole('group', { name: PHASE_STOPS_LEGEND });
    expect(group.querySelectorAll('input[type="checkbox"]')).toHaveLength(PHASE_ORDER.length);
  });

  it('shows the saved stops as checked', () => {
    useUiStore.setState({ phaseStops: [GamePhase.END_STEP] });
    render(<PhaseStopSettings />);

    expect(screen.getByRole('checkbox', { name: 'End Step' })).toBeChecked();
    expect(screen.getByRole('checkbox', { name: 'Upkeep' })).not.toBeChecked();
  });

  it('adds and removes a stop with a tap', async () => {
    const user = userEvent.setup();
    render(<PhaseStopSettings />);

    await user.click(screen.getByRole('checkbox', { name: 'Attackers' }));
    expect(useUiStore.getState().phaseStops).toEqual([GamePhase.DECLARE_ATTACKERS]);

    await user.click(screen.getByRole('checkbox', { name: 'Attackers' }));
    expect(useUiStore.getState().phaseStops).toEqual([]);
  });
});
