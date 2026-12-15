import { describe, expect, it, vi } from 'vitest';
import { act, renderHook } from '@testing-library/react';
import { REDUCED_MOTION_QUERY, usePrefersReducedMotion } from '../usePrefersReducedMotion';

type ChangeListener = (event: MediaQueryListEvent) => void;

function installMatchMedia(matches: boolean) {
  const listeners = new Set<ChangeListener>();
  const query = {
    matches,
    media: REDUCED_MOTION_QUERY,
    addEventListener: (_type: string, listener: ChangeListener) => listeners.add(listener),
    removeEventListener: (_type: string, listener: ChangeListener) => listeners.delete(listener),
  };
  vi.stubGlobal('matchMedia', vi.fn(() => query));
  return {
    set: (next: boolean) => {
      query.matches = next;
      listeners.forEach((listener) => listener({ matches: next } as MediaQueryListEvent));
    },
    restore: () => vi.unstubAllGlobals(),
  };
}

describe('usePrefersReducedMotion', () => {
  it('reports the system setting', () => {
    const media = installMatchMedia(true);
    const { result } = renderHook(() => usePrefersReducedMotion());
    expect(result.current).toBe(true);
    media.restore();
  });

  it('follows a change of the setting', () => {
    const media = installMatchMedia(false);
    const { result } = renderHook(() => usePrefersReducedMotion());
    expect(result.current).toBe(false);

    act(() => media.set(true));

    expect(result.current).toBe(true);
    media.restore();
  });

  it('is false where the browser has no media queries', () => {
    vi.stubGlobal('matchMedia', undefined);
    const { result } = renderHook(() => usePrefersReducedMotion());
    expect(result.current).toBe(false);
    vi.unstubAllGlobals();
  });
});
