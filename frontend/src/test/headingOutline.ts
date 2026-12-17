const HEADING_SELECTOR = 'h1, h2, h3, h4, h5, h6';
const TAG_LEVEL = /^H([1-6])$/;

/** The level of each heading under `root`, in document order. */
export function headingLevels(root: ParentNode): number[] {
  return Array.from(root.querySelectorAll(HEADING_SELECTOR), (heading) => Number(TAG_LEVEL.exec(heading.tagName)?.[1]));
}

/**
 * The levels that go more than one level deeper than the heading before them
 * (WCAG 1.3.1). `parentLevel` is the level of the heading the headings sit under,
 * 0 for a whole page.
 */
export function skippedHeadingLevels(levels: readonly number[], parentLevel = 0): number[] {
  return levels.filter((level, index) => level > (index === 0 ? parentLevel : levels[index - 1]) + 1);
}
