import type { LegalAction, SpellTarget, TargetKind } from '@mtg-server/client';

import { chooseTargets, type TargetedPermanent } from './greedy-targets';

const ME = 'alice';
const OPPONENT = 'bob';
const MY_CREATURE = 11;
const MY_SECOND_CREATURE = 12;
const THEIR_CREATURE = 21;
const THEIR_SECOND_CREATURE = 22;
const SPELL_ON_THE_STACK = 31;

const BATTLEFIELD: TargetedPermanent[] = [
	{ objectId: THEIR_CREATURE, controller: OPPONENT },
	{ objectId: MY_CREATURE, controller: ME },
	{ objectId: MY_SECOND_CREATURE, controller: ME },
	{ objectId: THEIR_SECOND_CREATURE, controller: OPPONENT },
];

function player(playerId: string): SpellTarget {
	return { player: { playerId } };
}

function object(objectId: number): SpellTarget {
	return { object: { objectId } };
}

/** A cast action with one target for each list of legal targets. */
function castWith(validKinds: TargetKind[], ...legalTargets: SpellTarget[][]): LegalAction {
	return {
		actionType: 'CAST_SPELL',
		objectId: 1,
		targetRequirements: legalTargets.map((targets) => ({ validKinds, legalTargets: targets })),
	};
}

describe('chooseTargets', () => {
	// Ragavan exiled an Ephemerate, and its new caster may target only a
	// creature that caster controls. The kind is CREATURE for every creature
	// spell, so the list is the only place that says so.
	it('takes a creature of the caster when the server lists no other creature', () => {
		const ephemerate = castWith(['CREATURE'], [object(MY_CREATURE), object(MY_SECOND_CREATURE)]);

		expect(chooseTargets(ephemerate, OPPONENT, BATTLEFIELD)).toEqual([object(MY_CREATURE)]);
	});

	it('never takes a target that the server does not list', () => {
		const actions = [
			castWith(['CREATURE'], [object(MY_SECOND_CREATURE)]),
			castWith(['CREATURE'], [object(THEIR_SECOND_CREATURE)]),
			castWith(['PLAYER'], [player(ME)]),
			castWith(['SPELL'], [object(SPELL_ON_THE_STACK)]),
		];

		for (const action of actions) {
			const listed = action.targetRequirements![0].legalTargets!;

			expect(chooseTargets(action, OPPONENT, BATTLEFIELD)).toEqual(listed);
		}
	});

	it('prefers the opponent to every permanent', () => {
		const bolt = castWith(
			['CREATURE', 'PLAYER'],
			[player(ME), object(THEIR_CREATURE), player(OPPONENT)],
		);

		expect(chooseTargets(bolt, OPPONENT, BATTLEFIELD)).toEqual([player(OPPONENT)]);
	});

	it('prefers the first listed permanent of the opponent to the rest', () => {
		const removal = castWith(
			['CREATURE'],
			[object(MY_CREATURE), object(THEIR_SECOND_CREATURE), object(THEIR_CREATURE)],
		);

		expect(chooseTargets(removal, OPPONENT, BATTLEFIELD)).toEqual([object(THEIR_SECOND_CREATURE)]);
	});

	it('chooses one target for each target of the action', () => {
		const action = castWith(['CREATURE'], [object(MY_CREATURE)], [object(THEIR_CREATURE)]);

		expect(chooseTargets(action, OPPONENT, BATTLEFIELD)).toEqual([
			object(MY_CREATURE),
			object(THEIR_CREATURE),
		]);
	});

	it('chooses a related target from the list of the earlier target it chose', () => {
		const action: LegalAction = {
			actionType: 'CAST_SPELL',
			objectId: 1,
			targetRequirements: [
				{ validKinds: ['PLAYER'], legalTargets: [player(ME), player(OPPONENT)] },
				{
					validKinds: ['CREATURE'],
					legalTargets: [object(MY_CREATURE), object(THEIR_CREATURE)],
					relation: {
						ofTarget: 0,
						choices: [
							{ earlierTarget: player(ME), legalTargets: [object(MY_CREATURE)] },
							{ earlierTarget: player(OPPONENT), legalTargets: [object(THEIR_CREATURE)] },
						],
					},
				},
			],
		};

		expect(chooseTargets(action, OPPONENT, BATTLEFIELD)).toEqual([
			player(OPPONENT),
			object(THEIR_CREATURE),
		]);
		expect(chooseTargets(action, OPPONENT, BATTLEFIELD, new Set([THEIR_CREATURE]))).toBeUndefined();
	});

	it('chooses no targets for an action without targets', () => {
		const action: LegalAction = { actionType: 'CAST_SPELL', objectId: 1 };

		expect(chooseTargets(action, OPPONENT, BATTLEFIELD)).toEqual([]);
	});

	it('gives up when the server lists no target for one of them', () => {
		const action = castWith(['CREATURE'], [object(MY_CREATURE)], []);

		expect(chooseTargets(action, OPPONENT, BATTLEFIELD)).toBeUndefined();
	});
});
