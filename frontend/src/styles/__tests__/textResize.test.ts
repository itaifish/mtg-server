import { describe, expect, it } from 'vitest';
import { readStyles } from './readStyles';

const globalCss = readStyles('global.css');
const accessibilityCss = readStyles('accessibility.css');

const ROOT_RULES = /(?:^|\n)\s*html\s*\{([^}]*)\}/g;
const FONT_SIZE = /font-size:\s*([^;]+);/;
const MEDIA_WIDTH = /@media \(max-width: ([^)]+)\)/g;
const PERCENT = /^\d+(?:\.\d+)?%$/;
const EM = /^\d+(?:\.\d+)?em$/;
const VIEWPORT_SIZING = /vw|vh|vmin|vmax|clamp/;

function rootFontSizes(css: string): string[] {
  return Array.from(css.matchAll(ROOT_RULES), (match) => FONT_SIZE.exec(match[1])?.[1].trim())
    .filter((size): size is string => size !== undefined);
}

function widthBreakpoints(css: string): string[] {
  return Array.from(css.matchAll(MEDIA_WIDTH), (match) => match[1]);
}

describe('text resize (WCAG 1.4.4)', () => {
  it('sets the root font size as a percentage of the browser default, so zoom and the default text size both scale it', () => {
    const sizes = rootFontSizes(globalCss);
    expect(sizes).toContain('100%');
    for (const size of sizes) expect(size).toMatch(PERCENT);
  });

  it('never ties the root font size to the viewport', () => {
    for (const size of rootFontSizes(globalCss)) expect(size).not.toMatch(VIEWPORT_SIZING);
  });

  it('switches to the phone layout at one width in em, so larger default text gets the narrow layout sooner (WCAG 1.4.10)', () => {
    const breakpoints = [...widthBreakpoints(globalCss), ...widthBreakpoints(accessibilityCss)];
    expect(breakpoints.length).toBeGreaterThan(0);
    for (const breakpoint of breakpoints) expect(breakpoint).toMatch(EM);
    expect(new Set(breakpoints).size).toBe(1);
  });
});
