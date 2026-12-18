import type { SpellTarget } from '@/types/actions';
import type { GetGameStateResponse } from '@/types/api';
import { IN_YOUR_GRAVEYARD_NOTE, targetWhereNote, YOURS_NOTE } from '../targetChoiceLabel';

const OWN_SIDE_NOTES: ReadonlySet<string | undefined> = new Set([YOURS_NOTE, IN_YOUR_GRAVEYARD_NOTE]);

export function choiceNotes(
  targets: readonly SpellTarget[],
  gameState: GetGameStateResponse | null,
  viewerId: string | undefined,
): (string | undefined)[] {
  const notes = targets.map((target) => targetWhereNote(target, gameState, viewerId));
  const objectNotes = new Set(notes.filter((_note, index) => 'object' in targets[index]));
  const allOnOneOwnSide = objectNotes.size === 1 && [...objectNotes].every((note) => OWN_SIDE_NOTES.has(note));
  return notes.map((note, index) => ('object' in targets[index] && allOnOneOwnSide ? undefined : note));
}
