import { PRESET_DECKS } from '@/utils/presetDecks';

/** The words of the lobby's bot option. */
export const BOT_OPPONENT_TEXT = {
  checkboxLabel: 'Play vs bot',
  deckLabel: "Bot's deck",
  submitLabel: 'Start game vs bot',
  checking: 'Asking the server whether it has the trained bot...',
  unreachable: 'The server did not say whether it has the trained bot, so the option is off.',
  noReason: 'This server has no trained bot.',
  noBotDeck: 'Choose a deck for the bot',
  trainedSuffix: ' (bot trained on this deck)',
  anyDeck: 'The bot plays any deck. No deck is marked as one it was trained on.',
  trainedOn: (names: string) =>
    `The bot was trained only on games between ${names}. It plays any deck, and plays those best.`,
} as const;

/** What the server said about its bot opponent. */
export type BotOpponentStatus =
  | { kind: 'checking' }
  | { kind: 'available'; trainedDeckIds: readonly string[] }
  | { kind: 'unavailable'; reason: string };

function joined(names: readonly string[]): string {
  return new Intl.ListFormat('en', { style: 'long', type: 'conjunction' }).format(names);
}

/** Says which preset decks the bot was trained on, with the names the deck picker shows. */
export function trainedHint(trainedDeckIds: readonly string[]): string {
  const names = PRESET_DECKS.filter((deck) => trainedDeckIds.includes(deck.id)).map((deck) => deck.name);
  if (names.length === 0) return BOT_OPPONENT_TEXT.anyDeck;
  return BOT_OPPONENT_TEXT.trainedOn(joined(names));
}

/** The line under the checkbox: why the option is off, or what the bot was trained on. */
export function statusText(status: BotOpponentStatus): string {
  const kind = status.kind;
  switch (kind) {
    case 'checking':
      return BOT_OPPONENT_TEXT.checking;
    case 'unavailable':
      return status.reason;
    case 'available':
      return trainedHint(status.trainedDeckIds);
    default: {
      const unknown: never = kind;
      return unknown;
    }
  }
}
