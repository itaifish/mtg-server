import { describe, expect, it } from 'vitest';
import { readStyles } from './readStyles';
import { defaultTheme } from '@/theme/defaultTheme';
import { picassoTheme } from '@/theme/picassoTheme';
import { shatteredTheme } from '@/theme/shatteredTheme';
import type { Theme, ThemeColors } from '@/theme';

const accessibilityCss = readStyles('accessibility.css');

/** WCAG 1.4.3: the least contrast of text against what is behind it. */
const TEXT_CONTRAST = 4.5;
/** WCAG 1.4.11: the least contrast of a focus ring or a control's edge against what is beside it. */
const NON_TEXT_CONTRAST = 3;

const HEX_DIGITS_PER_CHANNEL = 2;
const CHANNEL_MAX = 255;
const LINEAR_LIMIT = 0.03928;
const LINEAR_DIVISOR = 12.92;
const GAMMA_OFFSET = 0.055;
const GAMMA_DIVISOR = 1.055;
const GAMMA = 2.4;
const [RED_WEIGHT, GREEN_WEIGHT, BLUE_WEIGHT] = [0.2126, 0.7152, 0.0722];
const LUMINANCE_OFFSET = 0.05;

/** WCAG 2.2 relative luminance of a `#rrggbb` color. */
function luminance(hex: string): number {
  const channels = [0, 1, 2].map((index) => {
    const start = 1 + index * HEX_DIGITS_PER_CHANNEL;
    const value = parseInt(hex.slice(start, start + HEX_DIGITS_PER_CHANNEL), 16) / CHANNEL_MAX;
    return value <= LINEAR_LIMIT ? value / LINEAR_DIVISOR : ((value + GAMMA_OFFSET) / GAMMA_DIVISOR) ** GAMMA;
  });
  return RED_WEIGHT * channels[0] + GREEN_WEIGHT * channels[1] + BLUE_WEIGHT * channels[2];
}

function contrast(first: string, second: string): number {
  const [lighter, darker] = [luminance(first), luminance(second)].sort((a, b) => b - a);
  return (lighter + LUMINANCE_OFFSET) / (darker + LUMINANCE_OFFSET);
}

function declarations(selector: string): Record<string, string> {
  const start = accessibilityCss.indexOf(`${selector} {`);
  expect(start, `no "${selector}" block in accessibility.css`).toBeGreaterThanOrEqual(0);
  const block = accessibilityCss.slice(start, accessibilityCss.indexOf('}', start));
  return Object.fromEntries(Array.from(block.matchAll(/(--[\w-]+):\s*([^;]+);/g), (match) => [match[1], match[2].trim()]));
}

const THEME_VARIABLES: Record<string, keyof ThemeColors> = {
  '--color-gold': 'accent',
  '--color-bg': 'bg',
  '--color-text-muted': 'textMuted',
};

function resolved(theme: Theme, name: string): string {
  const themed = theme.cssOverrides ? declarations(`:root[data-theme="${theme.id}"]`) : {};
  const value = themed[name] ?? declarations(':root')[name];
  const reference = /^var\((--[\w-]+)\)$/.exec(value);
  return reference ? theme.colors[THEME_VARIABLES[reference[1]]] : value;
}

const THEMES = [defaultTheme, picassoTheme, shatteredTheme];
const backgrounds = (theme: Theme) => [theme.colors.bg, theme.colors.bgSecondary, theme.colors.surface];

describe.each(THEMES.map((theme) => [theme.name, theme] as const))('contrast in the %s theme', (_name, theme) => {
  it('gives body text and muted text 4.5:1 on every panel color', () => {
    for (const background of backgrounds(theme)) {
      expect(contrast(theme.colors.text, background)).toBeGreaterThanOrEqual(TEXT_CONTRAST);
      expect(contrast(theme.colors.textMuted, background)).toBeGreaterThanOrEqual(TEXT_CONTRAST);
    }
  });

  it('gives accent text, headings and links 4.5:1 on every panel color', () => {
    for (const background of backgrounds(theme)) {
      expect(contrast(resolved(theme, '--color-gold-text'), background)).toBeGreaterThanOrEqual(TEXT_CONTRAST);
    }
  });

  it('gives error text 4.5:1 on every panel color', () => {
    for (const background of [...backgrounds(theme), theme.colors.bgTertiary]) {
      expect(contrast(resolved(theme, '--color-danger-text'), background)).toBeGreaterThanOrEqual(TEXT_CONTRAST);
    }
  });

  it('gives the text on a primary button, a danger button and a priority pill 4.5:1', () => {
    expect(contrast(resolved(theme, '--color-on-gold'), theme.colors.accent)).toBeGreaterThanOrEqual(TEXT_CONTRAST);
    expect(contrast(theme.colors.text, resolved(theme, '--color-danger-fill'))).toBeGreaterThanOrEqual(TEXT_CONTRAST);
    expect(contrast(resolved(theme, '--color-on-highlight'), resolved(theme, '--color-highlight-fill'))).toBeGreaterThanOrEqual(TEXT_CONTRAST);
    expect(contrast(theme.colors.text, theme.colors.bgTertiary)).toBeGreaterThanOrEqual(TEXT_CONTRAST);
  });

  it('gives the focus ring and the edge of a text field 3:1 on every panel color', () => {
    for (const background of backgrounds(theme)) {
      expect(contrast(resolved(theme, '--color-focus'), background)).toBeGreaterThanOrEqual(NON_TEXT_CONTRAST);
      expect(contrast(resolved(theme, '--color-control-border'), background)).toBeGreaterThanOrEqual(NON_TEXT_CONTRAST);
    }
  });
});
