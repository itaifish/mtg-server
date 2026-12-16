import type { LegalAction, SpellTarget } from '@mtg-server/client';

import { costForTargets } from './target-cost';

const FULL_COST = ['{2}', '{U}'];
const LOWER_COST = ['{0}', '{U}'];
const BLUE_SPELL: SpellTarget = { object: { objectId: 51 } };
const WHITE_SPELL: SpellTarget = { object: { objectId: 52 } };
const OPPONENT: SpellTarget = { player: { playerId: 'bob' } };

const DISPUTE: LegalAction = {
	actionType: 'CAST_SPELL',
	objectId: 12,
	manaCost: FULL_COST,
	targetCosts: [{ targets: [BLUE_SPELL], manaCost: LOWER_COST }],
};

describe('costForTargets', () => {
	it('is the lower cost when a chosen target is listed with it', () => {
		expect(costForTargets(DISPUTE, [BLUE_SPELL])).toEqual(LOWER_COST);
	});

	it('is the listed cost when no chosen target is listed with a lower cost', () => {
		expect(costForTargets(DISPUTE, [WHITE_SPELL, OPPONENT])).toEqual(FULL_COST);
	});

	it('is the listed cost when the action has no target costs', () => {
		const bolt: LegalAction = { actionType: 'CAST_SPELL', objectId: 13, manaCost: ['{R}'] };

		expect(costForTargets(bolt, [OPPONENT])).toEqual(['{R}']);
	});

	it('matches a player target by its player', () => {
		const action: LegalAction = {
			...DISPUTE,
			targetCosts: [{ targets: [OPPONENT], manaCost: LOWER_COST }],
		};

		expect(costForTargets(action, [OPPONENT])).toEqual(LOWER_COST);
	});
});
