import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, renderHook } from '@testing-library/react';
import { useGameHotkeys } from '../useGameHotkeys';
import { useUiStore } from '@/stores/uiStore';
import { LegalActionType } from '@/types/enums';

describe('useGameHotkeys', () => {
  beforeEach(() => {
    useUiStore.getState().reset();
  });

  it('passes priority on space when the player may act', () => {
    const onPassPriority = vi.fn();
    renderHook(() => useGameHotkeys({ canPassPriority: true, hasPriority: true, onPassPriority }));

    fireEvent.keyDown(window, { key: ' ', code: 'Space' });
    expect(onPassPriority).toHaveBeenCalledTimes(1);
  });

  it('does nothing when there is no priority or no pass action', () => {
    const onPassPriority = vi.fn();
    const { rerender } = renderHook(
      ({ hasPriority, canPassPriority }) => useGameHotkeys({ canPassPriority, hasPriority, onPassPriority }),
      { initialProps: { hasPriority: false, canPassPriority: true } },
    );

    fireEvent.keyDown(window, { key: ' ', code: 'Space' });
    rerender({ hasPriority: true, canPassPriority: false });
    fireEvent.keyDown(window, { key: ' ', code: 'Space' });
    expect(onPassPriority).not.toHaveBeenCalled();
  });

  it('escapes targeting and casting', () => {
    useUiStore.setState({
      targetingMode: { actionType: LegalActionType.CAST_SPELL, requiredTargets: 1, selectedTargets: [] },
      pendingCast: { objectId: 1, cardName: 'Bolt', manaValue: 1 },
    });
    renderHook(() => useGameHotkeys({ canPassPriority: true, hasPriority: true, onPassPriority: vi.fn() }));

    fireEvent.keyDown(window, { key: 'Escape' });
    expect(useUiStore.getState().targetingMode).toBeNull();
    expect(useUiStore.getState().pendingCast).toBeNull();
  });
});