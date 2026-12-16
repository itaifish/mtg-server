import type { LegalAction, SpellTarget } from '@mtg-server/client';

import { chooseTargets, type TargetedPermanent } from './greedy-targets';

const ME = 'alice';
const OPPONENT = 'bob';
const MY_CREATURE = 11;
const THEIR_CREATURE = 21;
const THEIR_SECOND_CREATURE = 22;

const BATTLEFIELD: TargetedPermanent[] = [
	{ objectId: MY_CREATURE, controller: ME },
	{ objectId: THEIR_CREATURE, controller: OPPONENT },
	{ objectId: THEIR_SECOND_CREATURE, controller: OPPONENT },
];

function player(playerId: string): SpellTarget {
	return { player: { playerId } };
}

function object(objectId: number): SpellTarget {
	return { object: { objectId } };
}

function castWith(...legalTargets: SpellTarget[][]): LegalAction {
	return {
		actionType: 'CAST_SPELL',
		objectId: 1,
		targetRequirements: legalTargets.map((targets) => ({
			validKinds: ['CREATURE'],
			legalTargets: targets,
		})),
	};
}

describe('chooseTargets with excluded objects', () => {
	it('takes the best listed target that is not excluded', () => {
		const removal = castWith([
			object(MY_CREATURE),
			object(THEIR_CREATURE),
			object(THEIR_SECOND_CREATURE),
		]);

		expect(chooseTargets(removal, OPPONENT, BATTLEFIELD, new Set([THEIR_CREATURE]))).toEqual([
			object(THEIR_SECOND_CREATURE),
		]);
	});

	it('gives up when every listed target is excluded', () => {
		const removal = castWith([object(THEIR_CREATURE)]);

		expect(
			chooseTargets(removal, OPPONENT, BATTLEFIELD, new Set([THEIR_CREATURE])),
		).toBeUndefined();
	});

	it('never excludes a player', () => {
		const bolt = castWith([object(THEIR_CREATURE), player(OPPONENT)]);

		expect(chooseTargets(bolt, OPPONENT, BATTLEFIELD, new Set([THEIR_CREATURE]))).toEqual([
			player(OPPONENT),
		]);
	});

	it('excludes the object from every target of the action', () => {
		const action = castWith(
			[object(MY_CREATURE), object(THEIR_CREATURE)],
			[object(MY_CREATURE), object(THEIR_SECOND_CREATURE)],
		);

		expect(chooseTargets(action, OPPONENT, BATTLEFIELD, new Set([MY_CREATURE]))).toEqual([
			object(THEIR_CREATURE),
			object(THEIR_SECOND_CREATURE),
		]);
	});
});
