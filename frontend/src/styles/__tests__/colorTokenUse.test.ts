import { describe, expect, it } from 'vitest';

const sources = import.meta.glob<string>('../../components/**/*.tsx', { query: '?raw', import: 'default', eager: true });

const TEST_FILE = /\.test\.tsx$/;
/** WCAG 1.4.3: the fill colors used as a text color, which misses 4.5:1 in two themes. */
const FILL_AS_TEXT = /\bcolor: '?var\(--color-(danger|gold)\)/;
/** WCAG 1.4.3: light text on the bright danger red, which misses 4.5:1 in every theme. */
const TEXT_ON_BRIGHT_DANGER = /\bbackground: '?var\(--color-danger\)/;

const componentSources = Object.entries(sources).filter(([path]) => !TEST_FILE.test(path));

describe('color tokens in components (WCAG 1.4.3)', () => {
  it('finds the component sources', () => {
    expect(componentSources.length).toBeGreaterThan(0);
  });

  it.each(componentSources)('%s uses the text and fill variants of danger and gold', (_path, source) => {
    expect(source).not.toMatch(FILL_AS_TEXT);
    expect(source).not.toMatch(TEXT_ON_BRIGHT_DANGER);
  });
});
