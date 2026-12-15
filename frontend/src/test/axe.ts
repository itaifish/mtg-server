import { configureAxe } from 'vitest-axe';
import type AxeCore from 'axe-core';

/** The axe impact levels that fail a test. */
export const BLOCKING_IMPACTS = ['serious', 'critical'];

/** axe run options plus vitest-axe's `impactLevels` filter, which its types do not declare. */
type A11yRunOptions = AxeCore.RunOptions & { impactLevels?: string[] };

const runAxe = configureAxe({
  // The test DOM does no layout or painting, so the color contrast rule cannot run there.
  rules: { 'color-contrast': { enabled: false } },
} as A11yRunOptions);

/**
 * Runs axe-core and returns the results with the serious and critical impact
 * levels set, so `toHaveNoViolations` fails only on those.
 */
export function axe(element: Element): Promise<AxeCore.AxeResults> {
  return runAxe(element, { impactLevels: BLOCKING_IMPACTS } as A11yRunOptions);
}
