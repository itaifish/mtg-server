import { describe, expect, it } from 'vitest';
import { BOT_OPPONENT_TEXT, statusText, trainedHint, type BotOpponentStatus } from '../botOpponent';

const UNKNOWN_DECK_ID = 'a-deck-this-client-does-not-have';

describe('trainedHint', () => {
  it('names the trained presets as the deck picker names them', () => {
    expect(trainedHint(['ruby-storm', 'esper-goryos'])).toBe(
      "The bot was trained only on games between Ruby Storm and Esper Goryo's. It plays any deck, and plays those best.",
    );
  });

  it('says the bot plays any deck when no preset is one it was trained on', () => {
    expect(trainedHint([])).toBe(BOT_OPPONENT_TEXT.anyDeck);
    expect(trainedHint([UNKNOWN_DECK_ID])).toBe(BOT_OPPONENT_TEXT.anyDeck);
  });
});

describe('statusText', () => {
  it('has a line for every status', () => {
    const lines = {
      checking: BOT_OPPONENT_TEXT.checking,
      unavailable: 'This server has no trained bot model.',
      available: trainedHint(['ruby-storm']),
    } as const satisfies Record<BotOpponentStatus['kind'], string>;
    const statuses: BotOpponentStatus[] = [
      { kind: 'checking' },
      { kind: 'unavailable', reason: lines.unavailable },
      { kind: 'available', trainedDeckIds: ['ruby-storm'] },
    ];

    for (const status of statuses) {
      expect(statusText(status)).toBe(lines[status.kind]);
    }
  });
});
