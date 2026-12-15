import {
	CreateGameCommand,
	JoinGameCommand,
	LeaveGameCommand,
	SetReadyCommand,
	GetGameStateCommand,
	GetLegalActionsCommand,
	SubmitActionCommand,
} from '@mtg-server/client';
import type {
	GetGameStateCommandOutput,
	SubmitActionCommandOutput,
	LegalAction,
	ActionInput,
	DecklistEntry,
} from '@mtg-server/client';

import { createClient } from './test-helpers';

const client = createClient();

export interface GameSetup {
	gameId: string;
	aliceId: string;
	bobId: string;
}

/// The secret token of each player these helpers created, by player id.
const playerTokens = new Map<string, string>();

export function registerPlayerToken(playerId: string, playerToken: string): void {
	playerTokens.set(playerId, playerToken);
}

export function playerTokenOf(playerId: string): string {
	const playerToken = playerTokens.get(playerId);
	if (!playerToken) {
		throw new Error(`no player token registered for player ${playerId}`);
	}
	return playerToken;
}

/// With a player id, the state includes that player's hand.
export async function getState(
	gameId: string,
	playerId?: string,
): Promise<GetGameStateCommandOutput> {
	const playerToken = playerId ? playerTokenOf(playerId) : undefined;
	return client.send(new GetGameStateCommand({ gameId, playerToken }));
}

export async function getLegalActions(gameId: string, playerId: string): Promise<LegalAction[]> {
	const result = await client.send(
		new GetLegalActionsCommand({ gameId, playerId, playerToken: playerTokenOf(playerId) }),
	);
	return result.actions ?? [];
}

export async function submitAction(
	gameId: string,
	playerId: string,
	action: ActionInput,
): Promise<SubmitActionCommandOutput> {
	return client.send(
		new SubmitActionCommand({ gameId, playerId, playerToken: playerTokenOf(playerId), action }),
	);
}

export async function passPriority(
	gameId: string,
	playerId: string,
): Promise<SubmitActionCommandOutput> {
	return submitAction(gameId, playerId, { passPriority: {} });
}

export async function setupGame(decklist: DecklistEntry[]): Promise<GameSetup> {
	const create = await client.send(
		new CreateGameCommand({
			format: 'STANDARD',
			gameName: 'Test Game',
			playerName: 'Alice',
			decklist,
		}),
	);
	const join = await client.send(
		new JoinGameCommand({ gameId: create.gameId!, playerName: 'Bob', decklist }),
	);
	const gameId = create.gameId!;
	const aliceId = create.playerId!;
	const bobId = join.playerId!;
	registerPlayerToken(aliceId, create.playerToken!);
	registerPlayerToken(bobId, join.playerToken!);

	for (const playerId of [aliceId, bobId]) {
		await client.send(
			new SetReadyCommand({
				gameId,
				playerId,
				playerToken: playerTokenOf(playerId),
				ready: true,
			}),
		);
	}

	const state = await getState(gameId);
	const chooserId = state.playOrderChooserId!;
	await submitAction(gameId, chooserId, {
		chooseFirstPlayer: { firstPlayerId: aliceId },
	});

	await submitAction(gameId, aliceId, { keepHand: {} });
	await submitAction(gameId, bobId, { keepHand: {} });

	return { gameId, aliceId, bobId };
}

export function findAction(actions: LegalAction[], type: string): LegalAction | undefined {
	return actions.find((a) => a.actionType === type);
}

export function findAllActions(actions: LegalAction[], type: string): LegalAction[] {
	return actions.filter((a) => a.actionType === type);
}

/// Pass priority until the active player reaches their precombat main phase, the
/// first point in a turn where a land can be played.
export async function advanceToPrecombatMain(
	gameId: string,
	maxPasses = 20,
): Promise<GetGameStateCommandOutput> {
	let state = await getState(gameId);
	for (let i = 0; i < maxPasses && state.phase !== 'PRECOMBAT_MAIN'; i++) {
		const priorityId = state.priorityPlayerId;
		if (!priorityId) break;
		await passPriority(gameId, priorityId);
		state = await getState(gameId);
	}
	return state;
}

/// Pass priority for both players until the game state changes
/// (turn advances, stack resolves, etc.) or max iterations reached.
export async function passBothUntilChange(
	gameId: string,
	aliceId: string,
	bobId: string,
	maxPasses = 20,
): Promise<GetGameStateCommandOutput> {
	const initial = await getState(gameId);
	for (let i = 0; i < maxPasses; i++) {
		const state = await getState(gameId);
		if (state.status === 'FINISHED') return state;
		if (state.actionCount! > initial.actionCount! + i * 2 + 2) return state;

		if (state.priorityPlayerId === aliceId) {
			await passPriority(gameId, aliceId);
		} else if (state.priorityPlayerId === bobId) {
			await passPriority(gameId, bobId);
		} else {
			break;
		}
	}
	return getState(gameId);
}

/// Clean up a game by having all players leave (if in lobby) or concede.
export async function cleanupGame(gameId: string, playerIds: string[]): Promise<void> {
	try {
		const state = await getState(gameId);
		if (state.status === 'WAITING_FOR_PLAYERS' || state.status === 'CHOOSING_PLAY_ORDER') {
			for (const pid of playerIds) {
				try {
					await client.send(
						new LeaveGameCommand({ gameId, playerId: pid, playerToken: playerTokenOf(pid) }),
					);
				} catch {
					// already left or game deleted
				}
			}
		} else {
			// The game is in progress, so every player who can still concede does.
			for (const pid of playerIds) {
				try {
					await submitAction(gameId, pid, { concede: {} });
				} catch {
					// already lost or game over
				}
			}
		}
	} catch {
		// game already deleted
	}
}
