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
	GetLegalActionsCommandOutput,
	SubmitActionCommandOutput,
	LegalAction,
	ActionInput,
	DecklistEntry,
	SpellTarget,
} from '@mtg-server/client';

import { defaultAnswer } from './decision-answers';
import type { Deck } from './decks';
import type { ManaPlan } from './mana-plan';
import { createClient } from './test-helpers';

const client = createClient();

export interface GameSetup {
	gameId: string;
	aliceId: string;
	bobId: string;
}

/** The server's reason for refusing any action while a decision is open. */
const CHOICE_PENDING = 'a choice must be answered first';
const ILLEGAL_ACTION_ERROR = 'IllegalActionError';
const FINISHED = 'FINISHED';
/**
 * An answer can open the next decision (one per attacker that divides its
 * damage), so this only stops a loop that makes no progress.
 */
const MAX_CHAINED_DECISIONS = 50;

/** The players of each game these helpers created, by game id. */
const gamePlayers = new Map<string, string[]>();

export function registerGamePlayers(gameId: string, playerIds: string[]): void {
	gamePlayers.set(gameId, playerIds);
}

/** The secret token of each player these helpers created, by player id. */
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

/** With a player id, the state includes that player's hand. */
export async function getState(
	gameId: string,
	playerId?: string,
): Promise<GetGameStateCommandOutput> {
	const playerToken = playerId ? playerTokenOf(playerId) : undefined;
	return client.send(new GetGameStateCommand({ gameId, playerToken }));
}

/** The player's legal actions and the decision waiting on them, if any. */
export async function getPlayerOptions(
	gameId: string,
	playerId: string,
): Promise<GetLegalActionsCommandOutput> {
	return client.send(
		new GetLegalActionsCommand({ gameId, playerId, playerToken: playerTokenOf(playerId) }),
	);
}

export async function getLegalActions(gameId: string, playerId: string): Promise<LegalAction[]> {
	return (await getPlayerOptions(gameId, playerId)).actions ?? [];
}

export interface GameView {
	/** The state as a spectator sees it, without any hand. */
	state: GetGameStateCommandOutput;
	/** Each listed player's options, by player id. */
	options: Map<string, GetLegalActionsCommandOutput>;
}

/**
 * Reads the state and every listed player's options in parallel, so a
 * driver loop waits for one round trip per step instead of one per read.
 */
export async function viewGame(gameId: string, playerIds: string[]): Promise<GameView> {
	const [state, ...options] = await Promise.all([
		getState(gameId),
		...playerIds.map((playerId) => getPlayerOptions(gameId, playerId)),
	]);
	return { state, options: new Map(playerIds.map((playerId, i) => [playerId, options[i]])) };
}

/** The player who must answer the open decision, from a view of the game. */
export function decidingPlayer(view: GameView): string | undefined {
	return [...view.options].find(([, options]) => options.pendingDecision?.decision)?.[0];
}

/** Sends the default answer to the decision the view shows open. */
export async function answerDecisionIn(
	gameId: string,
	view: GameView,
	playerId: string,
): Promise<SubmitActionCommandOutput> {
	const decision = view.options.get(playerId)!.pendingDecision!.decision!;
	return submitAction(gameId, playerId, { makeChoice: defaultAnswer(decision) });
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

/** Answers decisions for every player of the game until none is open. */
async function answerAllPendingDecisions(
	gameId: string,
	playerIds: string[],
): Promise<SubmitActionCommandOutput | undefined> {
	let last: SubmitActionCommandOutput | undefined;
	for (let i = 0; i < MAX_CHAINED_DECISIONS; i++) {
		const view = await viewGame(gameId, playerIds);
		const decider = decidingPlayer(view);
		if (!decider) return last;
		last = await answerDecisionIn(gameId, view, decider);
	}
	throw new Error(
		`decisions in game ${gameId} kept opening after ${MAX_CHAINED_DECISIONS} answers`,
	);
}

function isChoicePending(error: unknown): boolean {
	return (
		error instanceof Error &&
		error.name === ILLEGAL_ACTION_ERROR &&
		error.message.includes(CHOICE_PENDING)
	);
}

/**
 * Passes priority. When an open decision blocks the pass (a cleanup discard
 * or a damage division in a long game), the open decisions get the default
 * answers instead. Answering moves the game on, so the pass is not retried.
 * A test that checks a decision reads it before its next pass.
 */
export async function passPriority(
	gameId: string,
	playerId: string,
): Promise<SubmitActionCommandOutput> {
	try {
		return await submitAction(gameId, playerId, { passPriority: {} });
	} catch (error) {
		if (!isChoicePending(error)) throw error;
		const answered = await answerAllPendingDecisions(gameId, gamePlayers.get(gameId) ?? [playerId]);
		if (!answered) throw error;
		return answered;
	}
}

/**
 * Activates the planned mana abilities in order, then casts the spell with
 * the planned payment. A mana ability can cost life (a painland deals 1
 * damage), so a tap can end the game, and the cast stops there.
 */
export async function castWithPlan(
	gameId: string,
	playerId: string,
	spell: LegalAction,
	plan: ManaPlan,
	targets: SpellTarget[],
): Promise<SubmitActionCommandOutput> {
	for (const tap of plan.taps) {
		const tapped = await submitAction(gameId, playerId, {
			activateManaAbility: { objectId: tap.objectId, abilityIndex: tap.abilityIndex },
		});
		if (tapped.status === FINISHED) return tapped;
	}
	return submitAction(gameId, playerId, {
		castSpell: {
			objectId: spell.objectId!,
			manaPayment: plan.payment.map((paidWith) => ({ paidWith })),
			targets,
		},
	});
}

export async function setupGame(decklist: DecklistEntry[]): Promise<GameSetup> {
	return setupMatch({ decklist, sideboard: [] }, { decklist, sideboard: [] });
}

/**
 * Creates a game where Alice and Bob bring different decks and sideboards,
 * readies both, lets Alice go first, and keeps both opening hands.
 */
export async function setupMatch(aliceDeck: Deck, bobDeck: Deck): Promise<GameSetup> {
	const create = await client.send(
		new CreateGameCommand({
			format: 'STANDARD',
			gameName: 'Test Game',
			playerName: 'Alice',
			...deckInput(aliceDeck),
		}),
	);
	const join = await client.send(
		new JoinGameCommand({ gameId: create.gameId!, playerName: 'Bob', ...deckInput(bobDeck) }),
	);
	const gameId = create.gameId!;
	const aliceId = create.playerId!;
	const bobId = join.playerId!;
	registerPlayerToken(aliceId, create.playerToken!);
	registerPlayerToken(bobId, join.playerToken!);
	registerGamePlayers(gameId, [aliceId, bobId]);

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

/**
 * An empty sideboard is left out of the request, as a client without one
 * would send it.
 */
function deckInput({ decklist, sideboard }: Deck): {
	decklist: DecklistEntry[];
	sideboard?: DecklistEntry[];
} {
	return sideboard.length > 0 ? { decklist, sideboard } : { decklist };
}

export function findAction(actions: LegalAction[], type: string): LegalAction | undefined {
	return actions.find((a) => a.actionType === type);
}

export function findAllActions(actions: LegalAction[], type: string): LegalAction[] {
	return actions.filter((a) => a.actionType === type);
}

/**
 * Pass priority until the active player reaches their precombat main phase, the
 * first point in a turn where a land can be played.
 */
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

/**
 * Pass priority for both players until the game state changes
 * (turn advances, stack resolves, etc.) or max iterations reached.
 */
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

/** Clean up a game by having all players leave (if in lobby) or concede. */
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
