import { GameFormat } from '@/types/enums';
import type { GameSummary } from '@/stores/lobbyStore';

export const FORMAT_LABELS = {
  [GameFormat.STANDARD]: 'Standard',
  [GameFormat.MODERN]: 'Modern',
  [GameFormat.LEGACY]: 'Legacy',
  [GameFormat.VINTAGE]: 'Vintage',
  [GameFormat.COMMANDER]: 'Commander',
  [GameFormat.PIONEER]: 'Pioneer',
  [GameFormat.PAUPER]: 'Pauper',
  [GameFormat.DRAFT]: 'Draft',
} as const satisfies Record<GameFormat, string>;

export function formatLabel(format: string): string {
  return FORMAT_LABELS[format as GameFormat] ?? format;
}

export const ALL_FORMATS = '';

export const FORMAT_FILTER_OPTIONS = [
  { value: ALL_FORMATS, label: 'All formats' },
  ...Object.values(GameFormat).map((format) => ({ value: format, label: FORMAT_LABELS[format] })),
];

export type GameSort = 'newest' | 'name' | 'format' | 'openSeats';

type Comparator = (a: GameSummary, b: GameSummary) => number;

const byName: Comparator = (a, b) => a.name.localeCompare(b.name);

/** `newest` keeps the server's order, which lists the newest game first. */
const COMPARATORS = {
  newest: () => 0,
  name: byName,
  format: (a, b) => formatLabel(a.format).localeCompare(formatLabel(b.format)) || byName(a, b),
  openSeats: (a, b) => a.playerCount - b.playerCount || byName(a, b),
} as const satisfies Record<GameSort, Comparator>;

export const SORT_OPTIONS: { value: GameSort; label: string }[] = [
  { value: 'newest', label: 'Newest first' },
  { value: 'name', label: 'Name' },
  { value: 'format', label: 'Format' },
  { value: 'openSeats', label: 'Most open seats' },
];

export function isGameSort(value: string): value is GameSort {
  return Object.hasOwn(COMPARATORS, value);
}

export type FormatFilter = GameFormat | typeof ALL_FORMATS;

export function isFormatFilter(value: string): value is FormatFilter {
  return value === ALL_FORMATS || Object.hasOwn(FORMAT_LABELS, value);
}

export interface GameListView {
  format: FormatFilter;
  sort: GameSort;
}

/** Filters and sorts the page of games the server returned. */
export function viewGames(games: readonly GameSummary[], view: GameListView): GameSummary[] {
  const shown = view.format === ALL_FORMATS ? [...games] : games.filter((game) => game.format === view.format);
  return shown.sort(COMPARATORS[view.sort]);
}
