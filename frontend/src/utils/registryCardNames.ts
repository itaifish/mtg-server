import type { DecklistEntry } from '@/types/models';

/**
 * The cards the server can build a deck from. The API has no operation that
 * lists them, so this is a copy of REGISTERED_CARDS in
 * server/src/cards/tests_completeness.rs. Update both lists together.
 */
export const REGISTRY_CARD_NAMES: ReadonlySet<string> = new Set([
  "Ajani's Pridemate",
  'Arena of Glory',
  'Centaur Courser',
  'Coral Merfolk',
  'Craw Wurm',
  'Divination',
  'Elvish Mystic',
  'Forest',
  'Goblin Piker',
  'Gray Ogre',
  'Grizzly Bears',
  'Guide of Souls',
  'Healing Salve',
  'Hill Giant',
  'Island',
  'Lightning Bolt',
  'Llanowar Elves',
  'Mind Rot',
  'Mountain',
  'Plains',
  'Runeclaw Bear',
  'Sacred Foundry',
  'Savannah Lions',
  'Siege Mastodon',
  'Soul Warden',
  'Swamp',
  'Walking Corpse',
]);

/** The names in `entries` that the server cannot build yet, each listed once, in deck order. */
export function cardsMissingFromRegistry(entries: DecklistEntry[]): string[] {
  const missing = entries
    .map((entry) => entry.cardName)
    .filter((name) => !REGISTRY_CARD_NAMES.has(name));
  return [...new Set(missing)];
}
