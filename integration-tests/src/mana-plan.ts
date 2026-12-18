import type { LegalAction, ManaPoolInfo, ManaPoolSlotInfo, ManaTypeEnum } from '@mtg-server/client';

/** One mana ability the server offers, with the unrestricted mana it makes. */
export interface ManaSource {
	objectId: number;
	abilityIndex: number;
	produced: ManaCounts;
}

export type ManaCounts = Record<ManaTypeEnum, number>;

/** The abilities to activate, in order, and one payment per cost symbol. */
export interface ManaPlan {
	taps: ManaSource[];
	payment: ManaTypeEnum[][];
}

const POOL_SLOTS = {
	WHITE: 'white',
	BLUE: 'blue',
	BLACK: 'black',
	RED: 'red',
	GREEN: 'green',
	COLORLESS: 'colorless',
} as const satisfies Record<ManaTypeEnum, keyof ManaPoolInfo>;

const SYMBOL_TYPES = {
	'{W}': 'WHITE',
	'{U}': 'BLUE',
	'{B}': 'BLACK',
	'{R}': 'RED',
	'{G}': 'GREEN',
	'{C}': 'COLORLESS',
} as const satisfies Record<string, ManaTypeEnum>;

const MANA_TYPES = Object.keys(POOL_SLOTS) as ManaTypeEnum[];
/**
 * Generic costs take colorless mana first, so colored mana stays for later
 * colored symbols.
 */
const GENERIC_ORDER: ManaTypeEnum[] = ['COLORLESS', 'WHITE', 'BLUE', 'BLACK', 'RED', 'GREEN'];
const GENERIC_SYMBOL = /^\{(\d+)\}$/;
const MANA_ABILITY = 'ACTIVATE_MANA_ABILITY';
/**
 * The cost kind of "Sacrifice a Food": the ability spends another
 * permanent, which a second source may need, so a plan leaves it out.
 */
const SACRIFICE_ANOTHER = 'SACRIFICE';

type CostSymbol = { kind: 'typed'; type: ManaTypeEnum } | { kind: 'generic'; amount: number };

export function emptyCounts(): ManaCounts {
	return { WHITE: 0, BLUE: 0, BLACK: 0, RED: 0, GREEN: 0, COLORLESS: 0 };
}

/**
 * The unrestricted mana in a pool. Restricted mana can pay only some costs,
 * so a plan does not count on it.
 */
export function unrestrictedCounts(pool: ManaPoolInfo | undefined): ManaCounts {
	const counts = emptyCounts();
	for (const type of MANA_TYPES) {
		const slot: ManaPoolSlotInfo | undefined = pool?.[POOL_SLOTS[type]];
		counts[type] = slot?.unrestricted ?? 0;
	}
	return counts;
}

/**
 * The mana abilities among a player's legal actions that make only
 * unrestricted mana and sacrifice no other permanent.
 */
export function manaSourcesIn(actions: LegalAction[]): ManaSource[] {
	return actions
		.filter((action) => action.actionType === MANA_ABILITY)
		.filter((action) => !(action.costs ?? []).some((cost) => cost.kind === SACRIFICE_ANOTHER))
		.filter((action) =>
			Object.values(action.manaProduced ?? {}).every(
				(slot) => (slot?.restricted ?? []).length === 0,
			),
		)
		.map((action) => ({
			objectId: action.objectId!,
			abilityIndex: action.abilityIndex!,
			produced: unrestrictedCounts(action.manaProduced),
		}))
		.filter((source) => Object.values(source.produced).some((amount) => amount > 0));
}

function parseSymbol(symbol: string): CostSymbol | undefined {
	if (symbol in SYMBOL_TYPES) {
		return { kind: 'typed', type: SYMBOL_TYPES[symbol as keyof typeof SYMBOL_TYPES] };
	}
	const generic = GENERIC_SYMBOL.exec(symbol);
	return generic ? { kind: 'generic', amount: Number(generic[1]) } : undefined;
}

/**
 * Plans how to pay `cost` from `pool` and the untapped `sources`, using one
 * ability per object. Returns undefined when the cost has a symbol this
 * planner does not pay (X, hybrid, Phyrexian, snow) or the mana is short.
 */
export function planPayment(
	cost: string[],
	pool: ManaCounts,
	sources: ManaSource[],
): ManaPlan | undefined {
	const symbols = cost.map(parseSymbol);
	if (symbols.some((symbol) => symbol === undefined)) return undefined;
	const available = { ...pool };
	const usedObjects = new Set<number>();
	const taps: ManaSource[] = [];
	const tap = (source: ManaSource) => {
		usedObjects.add(source.objectId);
		taps.push(source);
		for (const type of MANA_TYPES) available[type] += source.produced[type];
	};
	const unused = () => sources.filter((source) => !usedObjects.has(source.objectId));

	const payment: ManaTypeEnum[][] = symbols.map(() => []);
	const order = symbols
		.map((symbol, index) => ({ symbol: symbol!, index }))
		.sort((a, b) => Number(a.symbol.kind === 'generic') - Number(b.symbol.kind === 'generic'));

	for (const { symbol, index } of order) {
		if (symbol.kind === 'typed') {
			if (available[symbol.type] === 0) {
				const source = unused().find((candidate) => candidate.produced[symbol.type] > 0);
				if (!source) return undefined;
				tap(source);
			}
			available[symbol.type] -= 1;
			payment[index] = [symbol.type];
			continue;
		}
		for (let paid = 0; paid < symbol.amount; paid++) {
			let type = GENERIC_ORDER.find((candidate) => available[candidate] > 0);
			if (!type) {
				const source = unused()[0];
				if (!source) return undefined;
				tap(source);
				type = GENERIC_ORDER.find((candidate) => available[candidate] > 0);
				if (!type) return undefined;
			}
			available[type] -= 1;
			payment[index].push(type);
		}
	}
	return { taps, payment };
}
