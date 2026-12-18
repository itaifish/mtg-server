import { randomBytes } from 'node:crypto';
import { connect } from 'node:net';

import { CreateGameCommand, ListGamesCommand } from '@mtg-server/client';
import type { DecklistEntry } from '@mtg-server/client';

import { cleanupGame, registerPlayerToken } from './game-helpers';
import { API_URL, createClient, isLocal } from './test-helpers';

const client = createClient();

const LAND_DECK: DecklistEntry[] = [{ cardName: 'Island', count: 40 }];
const TAG_BYTES = 4;
const LIST_LIMIT = 20;
/** The server stops waiting for a request body after 10 s. */
const BODY_READ_TIMEOUT_MS = 10_000;
const STALLED_TEST_TIMEOUT_MS = BODY_READ_TIMEOUT_MS + 10_000;
const REQUEST_TIMEOUT = 408;
const DECLARED_BODY_BYTES = 100;
const SENT_BODY = '{"gam';

async function createNamed(gameName: string): Promise<{ gameId: string; playerId: string }> {
	const create = await client.send(
		new CreateGameCommand({
			format: 'STANDARD',
			gameName,
			playerName: 'Alice',
			decklist: LAND_DECK,
		}),
	);
	registerPlayerToken(create.playerId!, create.playerToken!);
	return { gameId: create.gameId!, playerId: create.playerId! };
}

async function namesMatching(search: string): Promise<string[]> {
	const listed = await client.send(new ListGamesCommand({ search, limit: LIST_LIMIT }));
	return (listed.games ?? []).map((game) => game.name!).sort();
}

/**
 * Sends the headers and part of the body, then waits, and resolves with
 * the status code of the response.
 */
function statusOfStalledRequest(): Promise<number> {
	const url = new URL(API_URL);
	return new Promise((resolve, reject) => {
		const socket = connect(Number(url.port), url.hostname, () => {
			socket.write(
				[
					'POST /games HTTP/1.1',
					`Host: ${url.host}`,
					'Content-Type: application/json',
					`Content-Length: ${DECLARED_BODY_BYTES}`,
					'',
					SENT_BODY,
				].join('\r\n'),
			);
		});
		let response = '';
		socket.on('data', (chunk) => {
			response += chunk.toString();
			const statusLine = /^HTTP\/1\.1 (\d{3})/.exec(response);
			if (statusLine) {
				socket.destroy();
				resolve(Number(statusLine[1]));
			}
		});
		socket.on('error', reject);
		socket.on('close', () => reject(new Error(`closed without a status: ${response}`)));
	});
}

describe('Store hardening', () => {
	const created: { gameId: string; playerId: string }[] = [];

	afterAll(async () => {
		for (const { gameId, playerId } of created) {
			await cleanupGame(gameId, [playerId]);
		}
	});

	it('treats % _ and backslash in a search as plain text', async () => {
		const tag = randomBytes(TAG_BYTES).toString('hex');
		const names = [
			`${tag} 100% sure`,
			`${tag} 100x sure`,
			`${tag} a_b`,
			`${tag} axb`,
			`${tag} c\\d`,
		];
		for (const name of names) {
			created.push(await createNamed(name));
		}

		expect(await namesMatching(`${tag} 100%`)).toEqual([names[0]]);
		expect(await namesMatching(`${tag} a_b`)).toEqual([names[2]]);
		expect(await namesMatching(`${tag} c\\d`)).toEqual([names[4]]);
		expect(await namesMatching(tag)).toHaveLength(names.length);
	});

	// A deployed stage sits behind API Gateway, which reads the body itself.
	(isLocal ? it : it.skip)(
		'answers 408 to a request whose body stops arriving',
		async () => {
			expect(await statusOfStalledRequest()).toBe(REQUEST_TIMEOUT);
		},
		STALLED_TEST_TIMEOUT_MS,
	);
});
