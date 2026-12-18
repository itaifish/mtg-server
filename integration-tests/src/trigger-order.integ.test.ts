import type {
	ActionInput,
	GamePhase,
	GetGameStateCommandOutput,
	LegalAction,
	OrderObjectsDecision,
	PendingDecisionInfo,
	PermanentInfo,
} from '@mtg-server/client';

import { defaultAnswer } from './decision-answers';
import {
	castWithPlan,
	cleanupGame,
	findAction,
	findAllActions,
	getPlayerOptions,
	getState,
	passPriority,
	setupGame,
	submitAction,
	type GameSetup,
} from './game-helpers';
import { manaSourcesIn, planPayment, unrestrictedCounts } from './mana-plan';
import { timeoutForRoundTrips } from './test-helpers';

const SWIFTSPEAR = 'Monastery Swiftspear';
const SHOW_OFF = 'Slickshot Show-Off';
const BOLT = 'Lightning Bolt';
const CREATURES = [SWIFTSPEAR, SHOW_OFF];
/**
 * Both creatures are 1/2. Casting a noncreature spell gives Swiftspear
 * +1/+1 (prowess) and Show-Off +2/+0.
 */
const BASE_POWER = 1;
const GROWN_POWER: Record<string, number> = { [SWIFTSPEAR]: 2, [SHOW_OFF]: 3 };
const STARTING_LIFE = 20;
const BOLT_DAMAGE = 3;
const ORDER_PROMPT = 'Order your triggered abilities';
const ILLEGAL_ACTION_ERROR = 'IllegalActionError';
const MAIN_PHASE: GamePhase = 'PRECOMBAT_MAIN';

/**
 * A third of the deck is each creature or the Bolt, so Alice has all three
 * and two Mountains within a few turns. The caps only end a game that never
 * gets there.
 */
const DECK = [
	{ cardName: 'Mountain', count: 22 },
	{ cardName: SWIFTSPEAR, count: 13 },
	{ cardName: SHOW_OFF, count: 13 },
	{ cardName: BOLT, count: 12 },
];
const TURN_CAP = 30;
const MAX_STOPS = 600;
/** Each stop reads the game and then acts. */
const SETUP_TIMEOUT_MS = timeoutForRoundTrips(2 * MAX_STOPS);

function abilityOf(name: string): string {
	return `${name} ability`;
}

function onBattlefield(state: GetGameStateCommandOutput, name: string): PermanentInfo | undefined {
	return (state.battlefield ?? []).find((permanent) => permanent.name === name);
}

function powerOf(state: GetGameStateCommandOutput, name: string): number | undefined {
	return onBattlefield(state, name)?.effectivePower;
}

function stackNames(state: GetGameStateCommandOutput): string[] {
	return (state.stack ?? []).map((entry) => entry.name!);
}

/**
 * Nothing happens outside Alice's first main phase, so a player with
 * nothing to do there passes once and anywhere else passes up to the next
 * first main phase.
 */
function passAction(phase: GamePhase): ActionInput {
	return phase === MAIN_PHASE
		? { passPriority: {} }
		: { setAutoPass: { mode: 'UNTIL_PHASE', stopAtPhase: MAIN_PHASE } };
}

/**
 * The cast Alice makes next: a creature she does not have out yet, or the
 * Bolt once both are out.
 */
function nextCast(state: GetGameStateCommandOutput, actions: LegalAction[]) {
	const nameOf = new Map((state.hand ?? []).map((card) => [card.objectId, card.name!]));
	const wanted = CREATURES.filter((name) => !onBattlefield(state, name));
	const names = wanted.length > 0 ? wanted : [BOLT];
	const cast = findAllActions(actions, 'CAST_SPELL').find((action) =>
		names.includes(nameOf.get(action.objectId) ?? ''),
	);
	return cast && { cast, name: nameOf.get(cast.objectId)! };
}

/**
 * Plays Alice's lands and creatures until she casts a Bolt at Bob with both
 * creatures on the battlefield. Bob does nothing.
 */
async function castBoltWithBothCreaturesOut({ gameId, aliceId, bobId }: GameSetup): Promise<void> {
	for (let stop = 0; stop < MAX_STOPS; stop++) {
		const [state, aliceOptions, bobOptions] = await Promise.all([
			getState(gameId, aliceId),
			getPlayerOptions(gameId, aliceId),
			getPlayerOptions(gameId, bobId),
		]);
		if (state.status === 'FINISHED' || state.turnNumber! > TURN_CAP) break;

		const pending = aliceOptions.pendingDecision ?? bobOptions.pendingDecision;
		if (pending) {
			await submitAction(gameId, pending.playerId!, {
				makeChoice: defaultAnswer(pending.decision!),
			});
			continue;
		}
		const player = state.priorityPlayerId!;
		const isAliceMain =
			player === aliceId &&
			state.activePlayerId === aliceId &&
			state.phase === MAIN_PHASE &&
			(state.stack ?? []).length === 0;
		if (!isAliceMain) {
			await submitAction(gameId, player, passAction(state.phase!));
			continue;
		}

		const actions = aliceOptions.actions ?? [];
		const land = findAction(actions, 'PLAY_LAND');
		if (land) {
			await submitAction(gameId, aliceId, { playLand: { objectId: land.objectId! } });
			continue;
		}
		const next = nextCast(state, actions);
		const alice = state.players?.find((candidate) => candidate.playerId === aliceId);
		const plan =
			next &&
			planPayment(
				next.cast.manaCost ?? [],
				unrestrictedCounts(alice?.manaPool),
				manaSourcesIn(actions),
			);
		if (!next || !plan) {
			await submitAction(gameId, aliceId, passAction(state.phase!));
			continue;
		}
		const isBolt = next.name === BOLT;
		await castWithPlan(
			gameId,
			aliceId,
			next.cast,
			plan,
			isBolt ? [{ player: { playerId: bobId } }] : [],
		);
		if (isBolt) return;
	}
	throw new Error(`Alice never cast ${BOLT} with ${CREATURES.join(' and ')} out`);
}

/**
 * CR 603.3b: a player who controls two abilities that trigger at the same
 * time chooses the order they go on the stack.
 */
describe('Trigger order', () => {
	let setup: GameSetup;
	let pending: PendingDecisionInfo;
	let order: OrderObjectsDecision;
	let sources: PermanentInfo[];
	/**
	 * The source that goes on the stack first, then the one that resolves
	 * first: the reverse of the order the server offers.
	 */
	let chosen: PermanentInfo[];

	beforeAll(async () => {
		setup = await setupGame(DECK);
		await castBoltWithBothCreaturesOut(setup);
		const [state, options] = await Promise.all([
			getState(setup.gameId),
			getPlayerOptions(setup.gameId, setup.aliceId),
		]);
		pending = options.pendingDecision!;
		order = pending?.decision?.orderObjects ?? { objectIds: [], cards: [] };
		sources = CREATURES.map((name) => onBattlefield(state, name)!);
		chosen = [...order.objectIds!]
			.reverse()
			.map((objectId) => sources.find((card) => card.objectId === objectId)!);
	}, SETUP_TIMEOUT_MS);

	afterAll(async () => {
		if (setup) await cleanupGame(setup.gameId, [setup.aliceId, setup.bobId]);
	});

	it('asks the controller to order the abilities of both sources', async () => {
		const { gameId, aliceId, bobId } = setup;
		const [state, bobOptions] = await Promise.all([
			getState(gameId),
			getPlayerOptions(gameId, bobId),
		]);

		expect(pending.playerId).toBe(aliceId);
		expect(pending.prompt).toContain(ORDER_PROMPT);
		expect([...order.objectIds!].sort()).toEqual(sources.map((card) => card.objectId).sort());
		expect((order.cards ?? []).map((card) => card.name).sort()).toEqual([...CREATURES].sort());
		expect(bobOptions.pendingDecision).toBeUndefined();
		expect(state.pendingDecision).toBeUndefined();
		expect(stackNames(state)).toEqual([BOLT]);
	});

	it('refuses an order that leaves an ability out', async () => {
		const { gameId, aliceId } = setup;
		const partial = { makeChoice: { orderObjects: { objectIds: [chosen[0].objectId!] } } };

		await expect(submitAction(gameId, aliceId, partial)).rejects.toMatchObject({
			name: ILLEGAL_ACTION_ERROR,
		});
		const options = await getPlayerOptions(gameId, aliceId);
		expect(options.pendingDecision?.decision?.orderObjects).toEqual(order);
	});

	it('puts the abilities on the stack in the chosen order', async () => {
		const { gameId, aliceId } = setup;
		await submitAction(gameId, aliceId, {
			makeChoice: { orderObjects: { objectIds: chosen.map((card) => card.objectId!) } },
		});

		const [state, options] = await Promise.all([
			getState(gameId),
			getPlayerOptions(gameId, aliceId),
		]);
		expect(options.pendingDecision).toBeUndefined();
		expect(stackNames(state)).toEqual([BOLT, ...chosen.map((card) => abilityOf(card.name!))]);
		expect(state.priorityPlayerId).toBe(aliceId);
		expect(CREATURES.map((name) => powerOf(state, name))).toEqual([BASE_POWER, BASE_POWER]);
	});

	it('resolves the ability that went on the stack last first', async () => {
		const { gameId, aliceId, bobId } = setup;
		const [early, late] = chosen.map((card) => card.name!);
		const resolveTop = async () => {
			await passPriority(gameId, aliceId);
			await passPriority(gameId, bobId);
			return getState(gameId);
		};

		const afterFirst = await resolveTop();
		expect(stackNames(afterFirst)).toEqual([BOLT, abilityOf(early)]);
		expect(powerOf(afterFirst, late)).toBe(GROWN_POWER[late]);
		expect(powerOf(afterFirst, early)).toBe(BASE_POWER);

		const afterSecond = await resolveTop();
		expect(stackNames(afterSecond)).toEqual([BOLT]);
		expect(powerOf(afterSecond, early)).toBe(GROWN_POWER[early]);

		const afterBolt = await resolveTop();
		const bob = afterBolt.players?.find((player) => player.playerId === bobId);
		const texts = (afterBolt.recentEvents ?? []).map((entry) => entry.text);
		expect(stackNames(afterBolt)).toEqual([]);
		expect(bob?.lifeTotal).toBe(STARTING_LIFE - BOLT_DAMAGE);
		expect(texts).toContain(`${BOLT} dealt ${BOLT_DAMAGE} damage to ${bob?.name}`);
	});
});
