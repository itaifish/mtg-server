import { randomUUID } from 'node:crypto';
import {
	CreateGameCommand,
	GetBotOpponentCommand,
	GetGameStateCommand,
	JoinGameCommand,
	type CreateGameCommandOutput,
	type GetGameStateCommandOutput,
} from '@mtg-server/client';
import { createClient } from './test-helpers';
import { ESPER_GORYOS, RUBY_STORM } from './decks';

const client = createClient();

const BOT = {
	trainedDeckIds: ['ruby-storm', 'esper-goryos'],
	name: 'Trained bot',
	format: 'MODERN',
	gameNamePrefix: 'Against the bot',
	personName: 'Alice',
	joinerName: 'Mallory',
	status: { waitingForPlayers: 'WAITING_FOR_PLAYERS', choosingPlayOrder: 'CHOOSING_PLAY_ORDER' },
	error: { validation: 'ValidationException', gameFull: 'GameFullError' },
	/** Every reason the server gives for offering no bot is a sentence. */
	unavailableReason: /\.$/,
	pollMs: 100,
	/** The bot chooses who plays first and keeps a hand within this time, model load included. */
	pregameTimeoutMs: 20_000,
	/**
	 * CI and the pipeline set this variable to this value for a server that has the model. A
	 * server whose model did not load then fails here.
	 */
	expected: { envVar: 'EXPECT_BOT_OPPONENT', value: '1' },
} as const;
const botIsExpected = process.env[BOT.expected.envVar] === BOT.expected.value;

function createAgainstBot(): Promise<CreateGameCommandOutput> {
	return client.send(
		new CreateGameCommand({
			format: BOT.format,
			gameName: `${BOT.gameNamePrefix} ${randomUUID()}`,
			playerName: BOT.personName,
			decklist: ESPER_GORYOS.decklist,
			sideboard: ESPER_GORYOS.sideboard,
			botOpponent: { decklist: RUBY_STORM.decklist, sideboard: RUBY_STORM.sideboard },
		}),
	);
}

function wait(ms: number): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, ms));
}

/** Reads the game until `done` holds for it. */
async function stateWhen(
	created: CreateGameCommandOutput,
	done: (state: GetGameStateCommandOutput) => boolean,
): Promise<GetGameStateCommandOutput> {
	const deadline = Date.now() + BOT.pregameTimeoutMs;
	for (;;) {
		const state = await client.send(
			new GetGameStateCommand({ gameId: created.gameId, playerToken: created.playerToken }),
		);
		if (done(state) || Date.now() > deadline) return state;
		await wait(BOT.pollMs);
	}
}

describe('GetBotOpponent', () => {
	it('says whether the bot is offered, why not, and which decks it was trained on', async () => {
		const offered = await client.send(new GetBotOpponentCommand({}));

		expect(offered.trainedDeckIds).toEqual(BOT.trainedDeckIds);
		if (botIsExpected) {
			expect(offered).toMatchObject({ available: true });
		}
		if (offered.available) {
			expect(offered.unavailableReason).toBeUndefined();
		} else {
			expect(offered.unavailableReason).toMatch(BOT.unavailableReason);
		}
	});
});

describe('CreateGame with a bot opponent', () => {
	it(
		'starts a game the bot plays in, or refuses with the reason when no bot is offered',
		async () => {
			const offered = await client.send(new GetBotOpponentCommand({}));
			if (!offered.available) {
				await expect(createAgainstBot()).rejects.toMatchObject({
					name: BOT.error.validation,
					message: offered.unavailableReason,
				});
				return;
			}

			const created = await createAgainstBot();
			const seated = await client.send(
				new GetGameStateCommand({ gameId: created.gameId, playerToken: created.playerToken }),
			);
			expect(seated.status).not.toBe(BOT.status.waitingForPlayers);
			expect(seated.players).toHaveLength(2);
			const bot = seated.players!.find((player) => player.playerId !== created.playerId);
			expect(bot?.name).toBe(BOT.name);

			await expect(
				client.send(
					new JoinGameCommand({
						gameId: created.gameId,
						playerName: BOT.joinerName,
						decklist: RUBY_STORM.decklist,
						sideboard: RUBY_STORM.sideboard,
					}),
				),
			).rejects.toMatchObject({ name: BOT.error.gameFull });

			// The bot acts with no request made for it: it picks who plays
			// first when the choice is its, then keeps a hand.
			const botHasActed = (state: GetGameStateCommandOutput): boolean =>
				state.status === BOT.status.choosingPlayOrder
					? state.playOrderChooserId === created.playerId
					: state.players!.some((player) => player.playerId !== created.playerId && player.hasKept);
			const reached = await stateWhen(created, botHasActed);
			expect(botHasActed(reached)).toBe(true);
		},
		BOT.pregameTimeoutMs * 2,
	);
});
