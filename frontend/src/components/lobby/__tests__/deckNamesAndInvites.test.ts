import { beforeEach, describe, expect, it } from 'vitest';
import { deckNameFor, rememberDeckName } from '../deckNames';
import { JOIN_QUERY_PARAM, invitePath, inviteUrl } from '../inviteLink';

const DECK_NAMES_KEY = 'mtg-lobby-deck-names';
const MAX_REMEMBERED_GAMES = 50;

describe('deck names', () => {
  beforeEach(() => localStorage.clear());

  it('remembers the deck brought to a game', () => {
    rememberDeckName('g1', 'Boros Energy');
    expect(deckNameFor('g1')).toBe('Boros Energy');
    expect(deckNameFor('g2')).toBeUndefined();
  });

  it('forgets the oldest games past the limit', () => {
    for (let i = 0; i <= MAX_REMEMBERED_GAMES; i++) rememberDeckName(`g${i}`, `deck ${i}`);
    expect(deckNameFor('g0')).toBeUndefined();
    expect(deckNameFor(`g${MAX_REMEMBERED_GAMES}`)).toBe(`deck ${MAX_REMEMBERED_GAMES}`);
  });

  it('reads a damaged entry as no names', () => {
    localStorage.setItem(DECK_NAMES_KEY, 'not json');
    expect(deckNameFor('g1')).toBeUndefined();
    rememberDeckName('g1', 'Eldrazi Tron');
    expect(deckNameFor('g1')).toBe('Eldrazi Tron');
  });

  it('is not listed as a saved deck', () => {
    rememberDeckName('g1', 'Boros Energy');
    expect(Object.keys(localStorage).some((key) => key.startsWith('mtg-deck-'))).toBe(false);
  });
});

describe('invite links', () => {
  it('opens the lobby with the game in the join parameter', () => {
    expect(invitePath('g 1')).toBe(`/?${JOIN_QUERY_PARAM}=g+1`);
    expect(new URL(inviteUrl('g 1', 'https://mtg.example')).searchParams.get(JOIN_QUERY_PARAM)).toBe('g 1');
  });
});
