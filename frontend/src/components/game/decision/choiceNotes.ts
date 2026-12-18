import type { SpellTarget } from '@/types/actions';
import type { GetGameStateResponse } from '@/types/api';
import { IN_YOUR_GRAVEYARD_NOTE, targetWhereNote, YOURS_NOTE } from '../targetChoiceLabel';
import { permanentDetails } from './permanentDetails';

const NOTE_SEPARATOR = ', ';

const OWN_SIDE_NOTES: ReadonlySet<string | undefined> = new Set([YOURS_NOTE, IN_YOUR_GRAVEYARD_NOTE]);

export function choiceNotes(
  targets: readonly SpellTarget[],
  gameState: GetGameStateResponse | null,
  viewerId: string | undefined,
): (string | undefined)[] {
  const notes = targets.map((target) => targetWhereNote(target, gameState, viewerId));
  const objectNotes = new Set(notes.filter((_note, index) => 'object' in targets[index]));
  const allOnOneOwnSide = objectNotes.size === 1 && [...objectNotes].every((note) => OWN_SIDE_NOTES.has(note));
  const details = permanentDetails(targets, gameState);
  return notes.map((note, index) => {
    const where = 'object' in targets[index] && allOnOneOwnSide ? undefined : note;
    const parts = [...(where === undefined ? [] : [where]), ...details[index]];
    return parts.length > 0 ? parts.join(NOTE_SEPARATOR) : undefined;
  });
}
