import { MtgServiceClient } from '@mtg-server/client';
import { HttpRequest } from '@smithy/protocol-http';

export const API_URL = process.env.API_URL!;
export const API_KEY = process.env.INTEG_TEST_API_KEY;
export const isLocal = !API_KEY;

/**
 * A round trip to the local server took about 20 ms with the whole suite
 * running on an idle machine, and about 25 ms with 16 of its 32 cores busy.
 * A deployed stage adds the network and API Gateway, so this allows several
 * times more.
 */
const SLOW_ROUND_TRIP_MS = 200;

/**
 * The timeout for a test that waits on at most `roundTrips` sequential
 * requests. Requests sent together with Promise.all count once.
 */
export function timeoutForRoundTrips(roundTrips: number): number {
	return roundTrips * SLOW_ROUND_TRIP_MS;
}

/** Every client this test file made, so the file can close their connections when it ends. */
const openClients: MtgServiceClient[] = [];

/** Closes the keep-alive sockets of every client, which would otherwise keep Jest running. */
export function destroyClients(): void {
	for (const client of openClients.splice(0)) {
		client.destroy();
	}
}

export function createClient({
	withApiKey = true,
}: { withApiKey?: boolean } = {}): MtgServiceClient {
	const client = new MtgServiceClient({ endpoint: API_URL });
	openClients.push(client);
	if (withApiKey && API_KEY) {
		// Middleware is inlined (not a standalone typed function) so its type is
		// inferred from the client's middlewareStack.add() signature. This avoids
		// depending on a separately-resolved @smithy/types, which drifted from the
		// generated SDK's copy and broke the alpha typecheck.
		const apiKey = API_KEY;
		client.middlewareStack.add(
			(next) => (args) => {
				if (HttpRequest.isInstance(args.request)) {
					args.request.headers['x-api-key'] = apiKey;
				}
				return next(args);
			},
			{ step: 'build', name: 'apiKeyHeader' },
		);
	}
	return client;
}
