import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const STYLES_DIRECTORY = join(dirname(fileURLToPath(import.meta.url)), '..');

/** The text of a stylesheet in `src/styles`. The test runner replaces CSS imports with nothing, so the file is read from disk. */
export function readStyles(fileName: string): string {
  return readFileSync(join(STYLES_DIRECTORY, fileName), 'utf8');
}
