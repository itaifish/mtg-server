import {
	CreateGameCommand,
	GetGameStateCommand,
	GetLegalActionsCommand,
	JoinGameCommand,
	LeaveGameCommand,
	SetReadyCommand,
	SubmitActionCommand,
} from '@mtg-server/client';
import type { GetGameStateCommandOutput } from '@mtg-server/client';

import {
	setupGame,
	setupMatch,
	getState,
	getLegalActions,
	submitAction,
	findAction,
	advanceToPrecombatMain,
	cleanupGame,
	playerTokenOf,
	registerPlayerToken,
} from './game-helpers';
import { createClient } from './test-helpers';

const client = createClient();

/** Lands only, so that the first main phase always has a land to play. */
const LAND_DECK = [
	{ cardName: 'Island', count: 20 },
	{ cardName: 'Mountain', count: 10 },
];

/** One spell only, so that every card in hand has the same known mana cost. */
const BOLT_DECK = [{ cardName: 'Lightning Bolt', count: 30 }];

const HIDDEN_CARD = 'Lightning Bolt';
const SIDEBOARD = [
	{ cardName: 'Torpor Orb', count: 1 },
	{ cardName: 'Trinisphere', count: 1 },
];

const OPENING_HAND_SIZE = 7;
const FORGED_TOKEN = 'not-a-player-token';
const UNAUTHORIZED = { name: 'UnauthorizedError' };
/** Bob's first cleanup comes within two turns, far fewer stops than this. */
const MAX_PRIORITY_STOPS = 100;
/** The setup takes about 40 seconds against the debug server in CI, and about 65 on a slow runner. */
const HIDDEN_INFO_TIMEOUT_MS = 120_000;

/**
 * Passes priority without answering any decision, until one waits on
 * `deciderId`. Returns false if none comes.
 */
async function passUntilDecisionFor(gameId: string, deciderId: string): Promise<boolean> {
	for (let stop = 0; stop < MAX_PRIORITY_STOPS; stop++) {
		if ((await getState(gameId, deciderId)).pendingDecision?.playerId === deciderId) return true;
		const { status, priorityPlayerId } = await getState(gameId);
		if (status === 'FINISHED' || !priorityPlayerId) return false;
		await submitAction(gameId, priorityPlayerId, { passPriority: {} });
	}
	return false;
}

describe('Hidden hands', () => {
	let gameId: string;
	let aliceId: string;
	let bobId: string;

	beforeAll(async () => {
		({ gameId, aliceId, bobId } = await setupGame(LAND_DECK));
	});

	afterAll(async () => {
		if (gameId) await cleanupGame(gameId, [aliceId, bobId]);
	});

	it('a request without a player token gets no hand', async () => {
		const state = await getState(gameId);

		expect(state.hand).toBeUndefined();
		expect(state.players!.map((p) => p.handSize)).toEqual([OPENING_HAND_SIZE, OPENING_HAND_SIZE]);
	});

	it('each player token returns the hand of its player and no other', async () => {
		const aliceHand = (await getState(gameId, aliceId)).hand!.map((c) => c.objectId);
		const bobHand = (await getState(gameId, bobId)).hand!.map((c) => c.objectId);

		expect(aliceHand).toHaveLength(OPENING_HAND_SIZE);
		expect(bobHand).toHaveLength(OPENING_HAND_SIZE);
		expect(aliceHand.filter((id) => bobHand.includes(id))).toEqual([]);
	});

	it('a forged player token is rejected', async () => {
		await expect(
			client.send(new GetGameStateCommand({ gameId, playerToken: FORGED_TOKEN })),
		).rejects.toMatchObject(UNAUTHORIZED);
	});

	it('a player id is not accepted as a player token', async () => {
		await expect(
			client.send(new GetGameStateCommand({ gameId, playerToken: aliceId })),
		).rejects.toMatchObject(UNAUTHORIZED);
	});
});

describe('Hidden events, decisions and sideboards', () => {
	let gameId: string;
	let aliceId: string;
	let bobId: string;
	let views: Record<'anonymous' | 'alice' | 'bob', GetGameStateCommandOutput>;

	/**
	 * Bob holds only spells and never casts one, so none of them ever
	 * reaches a public zone, and his turn ends with eight cards in hand.
	 */
	beforeAll(async () => {
		({ gameId, aliceId, bobId } = await setupMatch(
			{ decklist: LAND_DECK, sideboard: [] },
			{ decklist: BOLT_DECK, sideboard: SIDEBOARD },
		));
		expect(await passUntilDecisionFor(gameId, bobId)).toBe(true);
		views = {
			anonymous: await getState(gameId),
			alice: await getState(gameId, aliceId),
			bob: await getState(gameId, bobId),
		};
	}, HIDDEN_INFO_TIMEOUT_MS);

	afterAll(async () => {
		if (gameId) await cleanupGame(gameId, [aliceId, bobId]);
	});

	it('the deciding player sees the decision and its cards from the hand', () => {
		const decision = views.bob.pendingDecision!;
		const handIds = views.bob.hand!.map((card) => card.objectId);
		const candidates = (decision.decision!.chooseObjects!.legalTargets ?? []).map(
			(target) => target.object!.objectId,
		);

		expect(decision.playerId).toBe(bobId);
		expect(candidates.length).toBeGreaterThan(0);
		expect(candidates.every((id) => handIds.includes(id))).toBe(true);
	});

	it('the other player and an anonymous viewer get no decision', async () => {
		expect(views.alice.pendingDecision).toBeUndefined();
		expect(views.anonymous.pendingDecision).toBeUndefined();
		const aliceLegal = await client.send(
			new GetLegalActionsCommand({
				gameId,
				playerId: aliceId,
				playerToken: playerTokenOf(aliceId),
			}),
		);
		expect(aliceLegal.pendingDecision).toBeUndefined();
	});

	it('no viewer but Bob sees a card in his hand', () => {
		expect(JSON.stringify(views.alice)).not.toContain(HIDDEN_CARD);
		expect(JSON.stringify(views.anonymous)).not.toContain(HIDDEN_CARD);
		expect(views.anonymous.hand).toBeUndefined();
	});

	it('recent events never name a hidden card', () => {
		for (const view of Object.values(views)) {
			expect(view.recentEvents?.length).toBeGreaterThan(0);
			expect(JSON.stringify(view.recentEvents)).not.toContain(HIDDEN_CARD);
		}
	});

	it('no viewer sees a sideboard card', () => {
		for (const view of Object.values(views)) {
			for (const { cardName } of SIDEBOARD) {
				expect(JSON.stringify(view)).not.toContain(cardName);
			}
		}
	});
});

describe('Player token on player requests', () => {
	let gameId: string;
	let aliceId: string;
	let bobId: string;

	beforeAll(async () => {
		({ gameId, aliceId, bobId } = await setupGame(LAND_DECK));
	});

	afterAll(async () => {
		if (gameId) await cleanupGame(gameId, [aliceId, bobId]);
	});

	it('one player cannot act for another', async () => {
		const before = await getState(gameId);
		const actingId = before.priorityPlayerId!;
		const otherId = actingId === aliceId ? bobId : aliceId;

		await expect(
			client.send(
				new SubmitActionCommand({
					gameId,
					playerId: actingId,
					playerToken: playerTokenOf(otherId),
					action: { passPriority: {} },
				}),
			),
		).rejects.toMatchObject(UNAUTHORIZED);

		const after = await getState(gameId);
		expect(after.actionCount).toBe(before.actionCount);
		expect(after.priorityPlayerId).toBe(actingId);
	});

	it('one player cannot read the legal actions of another', async () => {
		await expect(
			client.send(
				new GetLegalActionsCommand({
					gameId,
					playerId: aliceId,
					playerToken: playerTokenOf(bobId),
				}),
			),
		).rejects.toMatchObject(UNAUTHORIZED);
	});

	it('a forged player token cannot act', async () => {
		await expect(
			client.send(
				new SubmitActionCommand({
					gameId,
					playerId: aliceId,
					playerToken: FORGED_TOKEN,
					action: { concede: {} },
				}),
			),
		).rejects.toMatchObject(UNAUTHORIZED);

		expect((await getState(gameId)).status).toBe('IN_PROGRESS');
	});
});

describe('Player token in the lobby', () => {
	it('one player cannot ready up or leave for another', async () => {
		const create = await client.send(
			new CreateGameCommand({
				format: 'STANDARD',
				gameName: 'Token Lobby',
				playerName: 'Alice',
				decklist: LAND_DECK,
			}),
		);
		const gameId = create.gameId!;
		const aliceId = create.playerId!;
		const join = await client.send(
			new JoinGameCommand({ gameId, playerName: 'Bob', decklist: LAND_DECK }),
		);
		const bobId = join.playerId!;
		registerPlayerToken(aliceId, create.playerToken!);
		registerPlayerToken(bobId, join.playerToken!);

		try {
			await expect(
				client.send(
					new SetReadyCommand({
						gameId,
						playerId: aliceId,
						playerToken: playerTokenOf(bobId),
						ready: true,
					}),
				),
			).rejects.toMatchObject(UNAUTHORIZED);

			await expect(
				client.send(
					new LeaveGameCommand({ gameId, playerId: aliceId, playerToken: playerTokenOf(bobId) }),
				),
			).rejects.toMatchObject(UNAUTHORIZED);

			const state = await getState(gameId);
			expect(state.players).toHaveLength(2);
			expect(state.players!.find((p) => p.playerId === aliceId)!.ready).toBe(false);
		} finally {
			await cleanupGame(gameId, [aliceId, bobId]);
		}
	});
});

describe('Legal action details', () => {
	it('a mana ability carries the ability index to activate it with', async () => {
		const { gameId, aliceId, bobId } = await setupGame(LAND_DECK);
		try {
			await advanceToPrecombatMain(gameId);
			const playLand = findAction(await getLegalActions(gameId, aliceId), 'PLAY_LAND');
			await submitAction(gameId, aliceId, { playLand: { objectId: playLand!.objectId! } });

			const manaAbility = findAction(
				await getLegalActions(gameId, aliceId),
				'ACTIVATE_MANA_ABILITY',
			);

			expect(manaAbility).toBeDefined();
			expect(manaAbility!.abilityIndex).toBe(0);
		} finally {
			await cleanupGame(gameId, [aliceId, bobId]);
		}
	});

	it('mana costs use the {R} notation in the hand and in legal actions', async () => {
		const { gameId, aliceId, bobId } = await setupGame(BOLT_DECK);
		try {
			await advanceToPrecombatMain(gameId);

			const hand = (await getState(gameId, aliceId)).hand!;
			expect(hand.length).toBeGreaterThan(0);
			for (const card of hand) {
				expect(card.manaCost).toEqual(['{R}']);
			}

			const castSpell = findAction(await getLegalActions(gameId, aliceId), 'CAST_SPELL');
			expect(castSpell).toBeDefined();
			expect(castSpell!.manaCost).toEqual(['{R}']);
		} finally {
			await cleanupGame(gameId, [aliceId, bobId]);
		}
	});
});
