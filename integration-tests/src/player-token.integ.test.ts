import {
	CreateGameCommand,
	GetGameStateCommand,
	GetLegalActionsCommand,
	JoinGameCommand,
	LeaveGameCommand,
	SetReadyCommand,
	SubmitActionCommand,
} from '@mtg-server/client';

import {
	setupGame,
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

/// Lands only, so that the first main phase always has a land to play.
const LAND_DECK = [
	{ cardName: 'Island', count: 20 },
	{ cardName: 'Mountain', count: 10 },
];

/// One spell only, so that every card in hand has the same known mana cost.
const BOLT_DECK = [{ cardName: 'Lightning Bolt', count: 30 }];

const OPENING_HAND_SIZE = 7;
const FORGED_TOKEN = 'not-a-player-token';
const UNAUTHORIZED = { name: 'UnauthorizedError' };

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
