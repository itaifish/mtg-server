import type { SpellTarget } from '@/types/actions';
import type { GetGameStateResponse } from '@/types/api';

const YOU_NOTE = 'you';
const OPPONENT_NOTE = 'opponent';
export const YOURS_NOTE = 'yours';
const ON_THE_STACK_NOTE = 'on the stack';
export const IN_YOUR_GRAVEYARD_NOTE = 'in your graveyard';
const IN_EXILE_NOTE = 'in exile';
const TAPPED_DETAIL = 'tapped';
const UNTAPPED_DETAIL = 'untapped';
const UNKNOWN_PLAYER = 'Player';
const DETAIL_SEPARATOR = ', ';

function playerNameOf(gameState: GetGameStateResponse, playerId: string): string | undefined {
  return gameState.players.find((player) => player.playerId === playerId)?.name;
}

function possessive(name: string | undefined): string | undefined {
  return name === undefined ? undefined : `${name}'s`;
}

export function targetWhereNote(
  target: SpellTarget,
  gameState: GetGameStateResponse | null,
  viewerId: string | null | undefined,
): string | undefined {
  if (!gameState) return undefined;
  if ('player' in target) {
    if (!viewerId) return undefined;
    return target.player.playerId === viewerId ? YOU_NOTE : OPPONENT_NOTE;
  }
  const objectId = target.object.objectId;
  const permanent = gameState.battlefield?.find((candidate) => candidate.objectId === objectId);
  if (permanent) {
    return permanent.controller === viewerId ? YOURS_NOTE : possessive(playerNameOf(gameState, permanent.controller));
  }
  if (gameState.stack?.some((entry) => entry.objectId === objectId)) return ON_THE_STACK_NOTE;
  const graveyard = gameState.graveyards?.find((zone) => zone.cards.some((card) => card.objectId === objectId));
  if (graveyard) {
    if (graveyard.playerId === viewerId) return IN_YOUR_GRAVEYARD_NOTE;
    const owner = possessive(playerNameOf(gameState, graveyard.playerId));
    return owner ? `in ${owner} graveyard` : undefined;
  }
  if (gameState.exile?.some((card) => card.objectId === objectId)) return IN_EXILE_NOTE;
  return undefined;
}

function nameOf(target: SpellTarget, gameState: GetGameStateResponse): string {
  if ('player' in target) return playerNameOf(gameState, target.player.playerId) ?? UNKNOWN_PLAYER;
  const objectId = target.object.objectId;
  const known = [
    ...(gameState.battlefield ?? []),
    ...(gameState.hand ?? []),
    ...(gameState.stack ?? []),
    ...(gameState.exile ?? []),
    ...(gameState.graveyards ?? []).flatMap((zone) => zone.cards),
  ].find((candidate) => candidate.objectId === objectId);
  return known?.name ?? `Object #${objectId}`;
}

function tappedDetail(target: SpellTarget, gameState: GetGameStateResponse): string | undefined {
  if ('player' in target) return undefined;
  const permanent = gameState.battlefield?.find((candidate) => candidate.objectId === target.object.objectId);
  if (!permanent) return undefined;
  const differs = (gameState.battlefield ?? []).some((other) => other.objectId !== permanent.objectId
    && other.name === permanent.name
    && other.controller === permanent.controller
    && other.tapped !== permanent.tapped);
  if (!differs) return undefined;
  return permanent.tapped ? TAPPED_DETAIL : UNTAPPED_DETAIL;
}

const ONE_CONTROLLER = 1;

export function listsSeveralControllers(
  targets: readonly SpellTarget[],
  gameState: GetGameStateResponse | null,
): boolean {
  const controllers = new Set(targets.flatMap((target) => {
    if ('player' in target) return [];
    const permanent = gameState?.battlefield?.find((candidate) => candidate.objectId === target.object.objectId);
    return permanent ? [permanent.controller] : [];
  }));
  return controllers.size > ONE_CONTROLLER;
}

function whereDetail(
  target: SpellTarget,
  gameState: GetGameStateResponse,
  viewerId: string | null | undefined,
  namesControllers: boolean,
): string | undefined {
  const note = targetWhereNote(target, gameState, viewerId);
  if (note === ON_THE_STACK_NOTE) return undefined;
  const isPermanent = 'object' in target
    && (gameState.battlefield ?? []).some((candidate) => candidate.objectId === target.object.objectId);
  return isPermanent && !namesControllers ? undefined : note;
}

export function targetChoiceLabel(
  target: SpellTarget,
  gameState: GetGameStateResponse | null,
  viewerId: string | null | undefined,
  namesControllers = true,
): string {
  if (!gameState) return 'target';
  const details = [whereDetail(target, gameState, viewerId, namesControllers), tappedDetail(target, gameState)]
    .filter((detail): detail is string => detail !== undefined);
  const name = nameOf(target, gameState);
  return details.length > 0 ? `${name} (${details.join(DETAIL_SEPARATOR)})` : name;
}
