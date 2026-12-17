import { describe, expect, it } from 'vitest';
import { readStyles } from './readStyles';

const accessibilityCss = readStyles('accessibility.css');
const globalCss = readStyles('global.css');

const WHITESPACE = /\s+/g;
const flat = (css: string) => css.replace(WHITESPACE, ' ');

describe('accessibility style rules', () => {
  it('loads the accessibility rules with the global styles', () => {
    expect(globalCss.startsWith("@import './accessibility.css';")).toBe(true);
  });

  it('draws a 3px focus ring on keyboard focus (WCAG 2.4.7)', () => {
    expect(flat(globalCss)).toContain(':focus-visible { outline: 3px solid var(--color-focus, #ffd166); outline-offset: 2px; }');
  });

  it('stops a theme from cutting the focus ring off a button (WCAG 2.4.7)', () => {
    expect(flat(accessibilityCss)).toContain('html[data-theme] button:focus-visible { clip-path: none; }');
  });

  it('keeps the ring inside the controls of a list that scrolls (WCAG 2.4.7)', () => {
    expect(flat(accessibilityCss)).toContain('.focus-inside :focus-visible { outline-offset: -3px; }');
  });

  it('gives buttons, list boxes and text fields a 24 by 24 pixel target (WCAG 2.5.8)', () => {
    const rule = /button,\s*select,\s*\[role="button"\],\s*input:not\(\[type="checkbox"\]\):not\(\[type="radio"\]\):not\(\[type="range"\]\)\s*\{\s*min-width: 24px;\s*min-height: 24px;\s*\}/;
    expect(accessibilityCss).toMatch(rule);
  });

  it('turns animation and transition off for a player who asked for less motion (WCAG 2.3.3)', () => {
    const start = globalCss.indexOf('@media (prefers-reduced-motion: reduce)');
    expect(start).toBeGreaterThanOrEqual(0);
    const rule = flat(globalCss.slice(start));
    expect(rule).toContain('animation-duration: 0.01ms !important;');
    expect(rule).toContain('animation-iteration-count: 1 !important;');
    expect(rule).toContain('transition-duration: 0.01ms !important;');
  });
});
