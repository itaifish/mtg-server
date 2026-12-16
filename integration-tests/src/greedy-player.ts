import type {
	ActionInput,
	GameLogEntry,
	GamePhase,
	GetGameStateCommandOutput,
	LegalAction,
	PermanentInfo,
	SpellTarget,
} from '@mtg-server/client';

import { defaultAnswer } from './decision-answers';
import {
	castWithPlan,
	decidingPlayer,
	getState,
	submitAction,
	viewGame,
	type GameView,
} from './game-helpers';
import { LogCollector } from './game-log';
import { manaSourcesIn, planPayment, unrestrictedCounts } from './mana-plan';
import { costForTargets } from './target-cost';
import { timeoutForRoundTrips } from './test-helpers';

const MAIN_PHASES = new Set(['PRECOMBAT_MAIN', 'POSTCOMBAT_MAIN']);
const CREATURE = 'Creature';
const PLANESWALKER = 'Planeswalker';
const HASTE = 'Haste';
const PLAYER_TARGET = 'PLAYER';
const LOYALTY_COST = 'LOYALTY';
/// A creature-only slot takes a creature. Other kinds need legality checks
/// this driver does not make, so it skips those spells.
const CREATURE_TARGET_KINDS = new Set(['CREATURE', 'PERMANENT']);
/// The spells whose creature target must be a creature the caster controls.
/// A legal action lists only the kinds of its targets, so the driver knows
/// these cards by name.
const TARGETS_CASTERS_CREATURE = new Set(['Ephemerate']);
/// The player whose turn it is not passes up to the next upkeep, which
/// starts that player's turn.
const WAITING_STOP: GamePhase = 'UPKEEP';
/// A player with nothing left to do in a turn passes up to the next draw
/// step, which is the other player's. That passes the other player's upkeep
/// too, where this player has nothing to do.
const TURN_END_STOP: GamePhase = 'DRAW';
/// The phase where the active player next has something to do, by the phase
/// that player passes in.
const NEXT_STOP = {
	UNTAP: 'PRECOMBAT_MAIN',
	UPKEEP: 'PRECOMBAT_MAIN',
	DRAW: 'PRECOMBAT_MAIN',
	PRECOMBAT_MAIN: 'DECLARE_ATTACKERS',
	BEGINNING_OF_COMBAT: 'DECLARE_ATTACKERS',
	DECLARE_ATTACKERS: 'POSTCOMBAT_MAIN',
	DECLARE_BLOCKERS: 'POSTCOMBAT_MAIN',
	FIRST_STRIKE_DAMAGE: 'POSTCOMBAT_MAIN',
	COMBAT_DAMAGE: 'POSTCOMBAT_MAIN',
	END_OF_COMBAT: 'POSTCOMBAT_MAIN',
	POSTCOMBAT_MAIN: TURN_END_STOP,
	END_STEP: TURN_END_STOP,
	CLEANUP: TURN_END_STOP,
} as const satisfies Record<GamePhase, GamePhase>;
const BEFORE_ATTACKS = new Set<GamePhase>(['PRECOMBAT_MAIN', 'BEGINNING_OF_COMBAT']);
/// The most requests a game has sent was about 55 a turn. The cap is close
/// to three times that, so a game that stops making progress fails instead
/// of hanging.
const REQUESTS_PER_TURN_CAP = 150;
/// Each driver step reads the game in one round trip and acts in the next.
const REQUESTS_PER_ROUND_TRIP = 2;

/// The most requests a greedy game played to `turnCap` may send.
export function greedyRequestCap(turnCap: number): number {
	return turnCap * REQUESTS_PER_TURN_CAP;
}

/// The timeout for a test that plays one greedy game to `turnCap`.
export function greedyGameTimeout(turnCap: number): number {
	return timeoutForRoundTrips(greedyRequestCap(turnCap) / REQUESTS_PER_ROUND_TRIP);
}

export interface GreedyOutcome {
	finalState: GetGameStateCommandOutput;
	spellsCast: number;
	attacks: number;
	/// Every request the driver sent, reads included.
	requests: number;
	/// The game log, joined from the state of every step.
	log: readonly GameLogEntry[];
	/// Log entries that no step's state showed.
	missedLogEntries: number;
}

interface Session {
	gameId: string;
	players: [string, string];
	requestCap: number;
	requests: number;
}

interface Turn {
	player: string;
	opponent: string;
	state: GetGameStateCommandOutput;
	actions: LegalAction[];
}

function spend(session: Session, requests: number): void {
	session.requests += requests;
	if (session.requests > session.requestCap) {
		throw new Error(`game ${session.gameId} needed more than ${session.requestCap} requests`);
	}
}

async function view(session: Session): Promise<GameView> {
	spend(session, session.players.length + 1);
	return viewGame(session.gameId, session.players);
}

/// Runs a request that the server must accept. A refusal fails the game
/// with the action in the message.
async function accepted<T>(action: unknown, request: () => Promise<T>): Promise<T> {
	try {
		return await request();
	} catch (error) {
		throw new Error(`the server refused ${JSON.stringify(action)}: ${String(error)}`, {
			cause: error,
		});
	}
}

async function send(session: Session, player: string, action: ActionInput): Promise<void> {
	spend(session, 1);
	await accepted(action, () => submitAction(session.gameId, player, action));
}

/// The name of each card in the player's hand, by object id.
async function handNames(session: Session, player: string): Promise<Map<number, string>> {
	spend(session, 1);
	const { hand } = await getState(session.gameId, player);
	return new Map((hand ?? []).map((card) => [card.objectId!, card.name!]));
}

/// Plays both sides of a game with one simple policy until it ends or
/// `turnCap` turns have started. In a main phase with an empty stack the
/// active player plays a land, activates a loyalty ability without targets,
/// and casts each spell the planner can pay for. Every creature that can
/// attack attacks the opponent, no creature blocks, and every decision gets
/// the default answer. A player with nothing to do passes with the server's
/// auto-pass up to the next phase where the driver acts. The driver sends
/// only actions the server lists as legal, so any refused action fails the
/// test, and so does a game that needs more than `greedyRequestCap(turnCap)`
/// requests.
export async function playGreedyGame(
	gameId: string,
	players: [string, string],
	turnCap: number,
): Promise<GreedyOutcome> {
	const session: Session = {
		gameId,
		players,
		requestCap: greedyRequestCap(turnCap),
		requests: 0,
	};
	const outcome = { spellsCast: 0, attacks: 0 };
	const log = new LogCollector();
	const loyaltyUsed = new Set<string>();
	const castsTried = new Set<string>();
	for (;;) {
		const seen = await view(session);
		const { state } = seen;
		log.add(state.recentEvents ?? []);
		if (state.status === 'FINISHED' || (state.turnNumber ?? 0) > turnCap) {
			return {
				finalState: state,
				...outcome,
				requests: session.requests,
				log: log.entries,
				missedLogEntries: log.missed,
			};
		}
		const decider = decidingPlayer(seen);
		if (decider) {
			const decision = seen.options.get(decider)!.pendingDecision!.decision!;
			await send(session, decider, { makeChoice: defaultAnswer(decision) });
			continue;
		}
		if (state.phase === 'DECLARE_BLOCKERS' && (await declareNoBlocks(session, seen))) continue;

		const player = state.priorityPlayerId;
		if (!player) throw new Error(`nobody has priority: ${JSON.stringify(state.phase)}`);
		const opponent = players.find((id) => id !== player)!;
		const turn: Turn = {
			player,
			opponent,
			state,
			actions: seen.options.get(player)?.actions ?? [],
		};
		const isActive = state.activePlayerId === player;
		const stackIsEmpty = (state.stack ?? []).length === 0;

		if (isActive && MAIN_PHASES.has(state.phase ?? '') && stackIsEmpty) {
			if ((await playLand(session, turn)) || (await activateLoyalty(session, turn, loyaltyUsed))) {
				continue;
			}
			if (await castSpell(session, turn, castsTried)) {
				outcome.spellsCast++;
				continue;
			}
		}
		if (isActive && state.phase === 'DECLARE_ATTACKERS' && hasAction(turn, 'DECLARE_ATTACKERS')) {
			if (await attackWithEverything(session, turn)) outcome.attacks++;
			continue;
		}
		await pass(session, turn);
	}
}

function hasAction(turn: Turn, type: string): boolean {
	return turn.actions.some((action) => action.actionType === type);
}

/// The phase where the active player stops next. A turn with no creature
/// to attack with has nothing left for that player after the first main
/// phase.
function nextStop(turn: Turn): GamePhase {
	const phase = turn.state.phase!;
	const hasNoAttack = BEFORE_ATTACKS.has(phase) && attackersOf(turn).length === 0;
	return hasNoAttack ? TURN_END_STOP : NEXT_STOP[phase];
}

/// The active player passes one priority while the stack holds something,
/// so that it resolves and the player can act again in the same phase. With
/// an empty stack that player passes up to `nextStop`. The other player
/// never responds, so that player passes up to `WAITING_STOP`. Auto-pass
/// still stops for a decision, for blockers and for a creature that must
/// attack.
async function pass(session: Session, turn: Turn): Promise<void> {
	const { state, player } = turn;
	const isActive = state.activePlayerId === player;
	const stopAtPhase = isActive ? nextStop(turn) : WAITING_STOP;
	const passesOnce = stopAtPhase === state.phase || (isActive && (state.stack ?? []).length > 0);
	await send(
		session,
		player,
		passesOnce ? { passPriority: {} } : { setAutoPass: { mode: 'UNTIL_PHASE', stopAtPhase } },
	);
}

async function declareNoBlocks(session: Session, seen: GameView): Promise<boolean> {
	for (const [player, options] of seen.options) {
		if ((options.actions ?? []).some((action) => action.actionType === 'DECLARE_BLOCKERS')) {
			await send(session, player, { declareBlockers: { blockers: [] } });
			return true;
		}
	}
	return false;
}

async function playLand(session: Session, turn: Turn): Promise<boolean> {
	const land = turn.actions.find((action) => action.actionType === 'PLAY_LAND');
	if (!land) return false;
	await send(session, turn.player, { playLand: { objectId: land.objectId! } });
	return true;
}

function permanent(turn: Turn, objectId: number | undefined): PermanentInfo | undefined {
	return (turn.state.battlefield ?? []).find((card) => card.objectId === objectId);
}

async function activateLoyalty(session: Session, turn: Turn, used: Set<string>): Promise<boolean> {
	const ability = turn.actions.find(
		(action) =>
			action.actionType === 'ACTIVATE_ABILITY' &&
			(action.targetRequirements ?? []).length === 0 &&
			(action.manaCost ?? []).length === 0 &&
			(action.costs ?? []).some((cost) => cost.kind === LOYALTY_COST) &&
			(permanent(turn, action.objectId)?.cardTypes ?? []).includes(PLANESWALKER) &&
			!used.has(`${turn.state.turnNumber}:${action.objectId}`),
	);
	if (!ability) return false;
	used.add(`${turn.state.turnNumber}:${ability.objectId}`);
	await send(session, turn.player, {
		activateAbility: {
			objectId: ability.objectId!,
			abilityIndex: ability.abilityIndex!,
			targets: [],
		},
	});
	return true;
}

/// One target per slot: the opponent when a player can be targeted, else the
/// first creature of `creatureController`. Undefined when a slot cannot be
/// filled that way.
function chooseTargets(
	turn: Turn,
	action: LegalAction,
	creatureController: string,
): SpellTarget[] | undefined {
	const targets: SpellTarget[] = [];
	for (const requirement of action.targetRequirements ?? []) {
		const kinds = requirement.validKinds ?? [];
		if (kinds.includes(PLAYER_TARGET)) {
			targets.push({ player: { playerId: turn.opponent } });
			continue;
		}
		if (!kinds.every((kind) => CREATURE_TARGET_KINDS.has(kind))) return undefined;
		const creature = (turn.state.battlefield ?? []).find(
			(card) => card.controller === creatureController && (card.cardTypes ?? []).includes(CREATURE),
		);
		if (!creature) return undefined;
		targets.push({ object: { objectId: creature.objectId! } });
	}
	return targets;
}

/// A cast can be abandoned by a decision on the way (CR 730.1), and the card
/// stays in hand, so each card is tried once per turn.
async function castSpell(session: Session, turn: Turn, tried: Set<string>): Promise<boolean> {
	const me = (turn.state.players ?? []).find((player) => player.playerId === turn.player);
	const pool = unrestrictedCounts(me?.manaPool);
	const sources = manaSourcesIn(turn.actions);
	const spells = turn.actions
		.filter((action) => action.actionType === 'CAST_SPELL')
		.filter((spell) => !tried.has(`${turn.state.turnNumber}:${spell.objectId}`));
	const hasTargets = spells.some((spell) => (spell.targetRequirements ?? []).length > 0);
	const names = hasTargets ? await handNames(session, turn.player) : new Map<number, string>();
	for (const spell of spells) {
		const name = names.get(spell.objectId!);
		const creatureController = TARGETS_CASTERS_CREATURE.has(name ?? '')
			? turn.player
			: turn.opponent;
		const targets = chooseTargets(turn, spell, creatureController);
		const plan = targets && planPayment(costForTargets(spell, targets), pool, sources);
		if (!targets || !plan) continue;
		tried.add(`${turn.state.turnNumber}:${spell.objectId}`);
		spend(session, plan.taps.length + 1);
		await accepted({ cast: name ?? spell.objectId, targets }, () =>
			castWithPlan(session.gameId, turn.player, spell, plan, targets),
		);
		return true;
	}
	return false;
}

function canAttack(card: PermanentInfo, player: string): boolean {
	return (
		card.controller === player &&
		(card.cardTypes ?? []).includes(CREATURE) &&
		!card.tapped &&
		(!card.summoningSick || (card.keywords ?? []).includes(HASTE))
	);
}

function attackersOf(turn: Turn): PermanentInfo[] {
	return (turn.state.battlefield ?? []).filter((card) => canAttack(card, turn.player));
}

async function attackWithEverything(session: Session, turn: Turn): Promise<boolean> {
	const attackers = attackersOf(turn).map((card) => ({
		objectId: card.objectId!,
		targetPlayerId: turn.opponent,
	}));
	await send(session, turn.player, { declareAttackers: { attackers } });
	return attackers.length > 0;
}
