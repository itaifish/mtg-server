import type {
	GetGameStateCommandOutput,
	LegalAction,
	PermanentInfo,
	SpellTarget,
} from '@mtg-server/client';

import {
	answerDecisionIn,
	castWithPlan,
	decidingPlayer,
	passPriority,
	submitAction,
	viewGame,
	type GameView,
} from './game-helpers';
import { manaSourcesIn, planPayment, unrestrictedCounts } from './mana-plan';
import { costForTargets } from './target-cost';
import { timeoutForRoundTrips } from './test-helpers';

const MAIN_PHASES = new Set(['PRECOMBAT_MAIN', 'POSTCOMBAT_MAIN']);
const CREATURE = 'Creature';
const PLANESWALKER = 'Planeswalker';
const HASTE = 'Haste';
const PLAYER_TARGET = 'PLAYER';
const LOYALTY_COST = 'LOYALTY';
/// A creature-only slot can take an opponent's creature. Other kinds need
/// legality checks this driver does not make, so it skips those spells.
const CREATURE_TARGET_KINDS = new Set(['CREATURE', 'PERMANENT']);
/// Far more steps than a 40-turn game takes, so a game that stops making
/// progress fails instead of hanging.
const MAX_STEPS = 20_000;
/// A game took about 60 round trips a turn.
const ROUND_TRIPS_PER_TURN = 75;

/// The timeout for a test that plays one greedy game to `turnCap`.
export function greedyGameTimeout(turnCap: number): number {
	return timeoutForRoundTrips(turnCap * ROUND_TRIPS_PER_TURN);
}

export interface GreedyOutcome {
	finalState: GetGameStateCommandOutput;
	spellsCast: number;
	attacks: number;
}

interface Turn {
	player: string;
	opponent: string;
	state: GetGameStateCommandOutput;
	actions: LegalAction[];
}

/// Plays both sides of a game with one simple policy until it ends or
/// `turnCap` turns have started. In a main phase with an empty stack the
/// active player plays a land, activates a loyalty ability without targets,
/// and casts each spell the planner can pay for. Every creature that can
/// attack attacks the opponent, no creature blocks, and every decision gets
/// the default answer. The driver sends only actions the server lists as
/// legal, so any refused action fails the test.
export async function playGreedyGame(
	gameId: string,
	players: [string, string],
	turnCap: number,
): Promise<GreedyOutcome> {
	const outcome = { spellsCast: 0, attacks: 0 };
	const loyaltyUsed = new Set<string>();
	const castsTried = new Set<string>();
	for (let step = 0; step < MAX_STEPS; step++) {
		const view = await viewGame(gameId, players);
		const { state } = view;
		if (state.status === 'FINISHED' || (state.turnNumber ?? 0) > turnCap) {
			return { finalState: state, ...outcome };
		}
		const decider = decidingPlayer(view);
		if (decider) {
			await answerDecisionIn(gameId, view, decider);
			continue;
		}
		if (state.phase === 'DECLARE_BLOCKERS' && (await declareNoBlocks(gameId, view))) continue;

		const player = state.priorityPlayerId;
		if (!player) throw new Error(`nobody has priority: ${JSON.stringify(state.phase)}`);
		const opponent = players.find((id) => id !== player)!;
		const turn: Turn = {
			player,
			opponent,
			state,
			actions: view.options.get(player)?.actions ?? [],
		};
		const isActive = state.activePlayerId === player;
		const stackIsEmpty = (state.stack ?? []).length === 0;

		if (isActive && MAIN_PHASES.has(state.phase ?? '') && stackIsEmpty) {
			if ((await playLand(gameId, turn)) || (await activateLoyalty(gameId, turn, loyaltyUsed))) {
				continue;
			}
			if (await castSpell(gameId, turn, castsTried)) {
				outcome.spellsCast++;
				continue;
			}
		}
		if (isActive && state.phase === 'DECLARE_ATTACKERS' && hasAction(turn, 'DECLARE_ATTACKERS')) {
			if (await attackWithEverything(gameId, turn)) outcome.attacks++;
			continue;
		}
		await passPriority(gameId, player);
	}
	throw new Error(`game ${gameId} made no progress in ${MAX_STEPS} steps`);
}

function hasAction(turn: Turn, type: string): boolean {
	return turn.actions.some((action) => action.actionType === type);
}

async function declareNoBlocks(gameId: string, view: GameView): Promise<boolean> {
	for (const [player, options] of view.options) {
		if ((options.actions ?? []).some((action) => action.actionType === 'DECLARE_BLOCKERS')) {
			await submitAction(gameId, player, { declareBlockers: { blockers: [] } });
			return true;
		}
	}
	return false;
}

async function playLand(gameId: string, turn: Turn): Promise<boolean> {
	const land = turn.actions.find((action) => action.actionType === 'PLAY_LAND');
	if (!land) return false;
	await submitAction(gameId, turn.player, { playLand: { objectId: land.objectId! } });
	return true;
}

function permanent(turn: Turn, objectId: number | undefined): PermanentInfo | undefined {
	return (turn.state.battlefield ?? []).find((card) => card.objectId === objectId);
}

async function activateLoyalty(gameId: string, turn: Turn, used: Set<string>): Promise<boolean> {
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
	await submitAction(gameId, turn.player, {
		activateAbility: {
			objectId: ability.objectId!,
			abilityIndex: ability.abilityIndex!,
			targets: [],
		},
	});
	return true;
}

/// One target per slot: the opponent when a player can be targeted, else the
/// first creature the opponent controls. Undefined when a slot cannot be
/// filled that way.
function chooseTargets(turn: Turn, action: LegalAction): SpellTarget[] | undefined {
	const targets: SpellTarget[] = [];
	for (const requirement of action.targetRequirements ?? []) {
		const kinds = requirement.validKinds ?? [];
		if (kinds.includes(PLAYER_TARGET)) {
			targets.push({ player: { playerId: turn.opponent } });
			continue;
		}
		if (!kinds.every((kind) => CREATURE_TARGET_KINDS.has(kind))) return undefined;
		const creature = (turn.state.battlefield ?? []).find(
			(card) => card.controller === turn.opponent && (card.cardTypes ?? []).includes(CREATURE),
		);
		if (!creature) return undefined;
		targets.push({ object: { objectId: creature.objectId! } });
	}
	return targets;
}

/// A cast can be abandoned by a decision on the way (CR 730.1), and the card
/// stays in hand, so each card is tried once per turn.
async function castSpell(gameId: string, turn: Turn, tried: Set<string>): Promise<boolean> {
	const me = (turn.state.players ?? []).find((player) => player.playerId === turn.player);
	const pool = unrestrictedCounts(me?.manaPool);
	const sources = manaSourcesIn(turn.actions);
	for (const spell of turn.actions.filter((action) => action.actionType === 'CAST_SPELL')) {
		const key = `${turn.state.turnNumber}:${spell.objectId}`;
		if (tried.has(key)) continue;
		const targets = chooseTargets(turn, spell);
		const plan = targets && planPayment(costForTargets(spell, targets), pool, sources);
		if (!targets || !plan) continue;
		tried.add(key);
		await castWithPlan(gameId, turn.player, spell, plan, targets);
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

async function attackWithEverything(gameId: string, turn: Turn): Promise<boolean> {
	const attackers = (turn.state.battlefield ?? [])
		.filter((card) => canAttack(card, turn.player))
		.map((card) => ({ objectId: card.objectId!, targetPlayerId: turn.opponent }));
	await submitAction(gameId, turn.player, { declareAttackers: { attackers } });
	return attackers.length > 0;
}
