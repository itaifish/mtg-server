import { AsyncLocalStorage } from 'node:async_hooks';
import { performance } from 'node:perf_hooks';

import { MtgServiceClient } from '@mtg-server/client';
import { HttpResponse } from '@smithy/protocol-http';

import type { LoadStats } from './stats';

const COMMAND_SUFFIX = /Command$/;
const ERROR_TYPE_HEADER = 'x-amzn-errortype';
const CONTENT_LENGTH_HEADER = 'content-length';
const UNKNOWN_ERROR_TYPE = 'unknown';
const MIN_ERROR_STATUS = 400;
const MIDDLEWARE_NAME = 'loadTestResponses';
/**
 * Agent options for an SDK request handler of the same class as the
 * client's. `NodeHttpHandler` caps the agents it creates at 50 sockets,
 * which would queue the requests of 50 games in the client.
 */
const UNLIMITED_AGENT = { keepAlive: true, maxSockets: Number.POSITIVE_INFINITY };

type HandlerClass = new (options: object) => MtgServiceClient['config']['requestHandler'];

/**
 * Gives the client agents with no socket limit, as many separate players
 * would have.
 */
function removeSocketLimit(client: MtgServiceClient): void {
	const Handler = client.config.requestHandler.constructor as HandlerClass;
	client.config.requestHandler = new Handler({
		httpAgent: UNLIMITED_AGENT,
		httpsAgent: UNLIMITED_AGENT,
	});
}

/**
 * Thrown by every request a game sends after the run's deadline, so the
 * game stops where it is.
 */
export class DeadlineReached extends Error {
	constructor() {
		super('the load test deadline passed');
		this.name = 'DeadlineReached';
	}
}

interface RequestScope {
	/** Requests after this time, in `performance.now()` milliseconds, throw. */
	deadline: number;
}

const scope = new AsyncLocalStorage<RequestScope>();

/** Runs `body` so that its requests throw `DeadlineReached` after `deadline`. */
export function withDeadline<T>(deadline: number, body: () => Promise<T>): Promise<T> {
	return scope.run({ deadline }, body);
}

/** Runs `body` with no deadline, so a game can be cleaned up after the run. */
export function withoutDeadline<T>(body: () => Promise<T>): Promise<T> {
	return scope.run({ deadline: Number.POSITIVE_INFINITY }, body);
}

function operationOf(commandName: string): string {
	return commandName.replace(COMMAND_SUFFIX, '');
}

function header(response: HttpResponse, name: string): string | undefined {
	return response.headers[name] ?? response.headers[name.toUpperCase()];
}

/**
 * The status and size of every HTTP response, including the ones the SDK
 * retries, so a retried 5xx is still counted.
 */
function addResponseMiddleware(client: MtgServiceClient, stats: LoadStats): void {
	client.middlewareStack.add(
		(next, context) => async (args) => {
			const result = await next(args);
			const operation = operationOf(context.commandName ?? UNKNOWN_ERROR_TYPE);
			if (HttpResponse.isInstance(result.response)) {
				const { response } = result;
				const length = Number(header(response, CONTENT_LENGTH_HEADER));
				if (Number.isFinite(length)) stats.recordResponseBytes(operation, length);
				if (response.statusCode >= MIN_ERROR_STATUS) {
					const type = header(response, ERROR_TYPE_HEADER) ?? UNKNOWN_ERROR_TYPE;
					stats.recordError(operation, response.statusCode, type);
				}
			}
			return result;
		},
		{ step: 'deserialize', name: MIDDLEWARE_NAME, priority: 'low' },
	);
}

function hasHttpStatus(error: unknown): boolean {
	const metadata = (error as { $metadata?: { httpStatusCode?: number } }).$metadata;
	return metadata?.httpStatusCode !== undefined;
}

/**
 * Times every request any `MtgServiceClient` sends. A request that fails
 * without an HTTP response, such as a reset connection, counts as an error
 * named by its code. The response middleware counts the others.
 */
export function instrumentClients(stats: LoadStats): void {
	const instrumented = new WeakSet<MtgServiceClient>();
	const send = MtgServiceClient.prototype.send;
	const timedSend = async function (this: MtgServiceClient, ...args: unknown[]) {
		const deadline = scope.getStore()?.deadline ?? Number.POSITIVE_INFINITY;
		if (performance.now() > deadline) throw new DeadlineReached();
		if (!instrumented.has(this)) {
			instrumented.add(this);
			removeSocketLimit(this);
			addResponseMiddleware(this, stats);
		}
		const command = args[0] as { constructor: { name: string } };
		const operation = operationOf(command.constructor.name);
		const start = performance.now();
		try {
			return await (send as (...a: unknown[]) => Promise<unknown>).apply(this, args);
		} catch (error) {
			if (!hasHttpStatus(error)) {
				const code = (error as { code?: string }).code ?? (error as Error).name;
				stats.recordError(operation, undefined, code);
			}
			throw error;
		} finally {
			stats.recordLatency(operation, performance.now() - start);
		}
	};
	MtgServiceClient.prototype.send = timedSend as typeof send;
}
