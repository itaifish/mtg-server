import type { GameLogEntry } from '@mtg-server/client';

import { LOG_CAPACITY, LogCollector, turnMarker } from './game-log';

const UPKEEP_TEXT = 'Turn 3, Alice: upkeep step';
const DRAW_TEXT = 'Alice drew a card';
const OVERLAP = 2;

function entry(sequence: number, text = `event ${sequence}`): GameLogEntry {
	return { sequence, text };
}

function run(first: number, length: number): GameLogEntry[] {
	return Array.from({ length }, (_, index) => entry(first + index));
}

describe('turnMarker', () => {
	it('reads the turn and the active player from a step entry', () => {
		expect(turnMarker(entry(0, UPKEEP_TEXT))).toEqual({ turn: 3, playerName: 'Alice' });
	});

	it('is undefined for an entry that starts no step', () => {
		expect(turnMarker(entry(0, DRAW_TEXT))).toBeUndefined();
	});
});

describe('LogCollector', () => {
	it('keeps each entry once across snapshots that overlap', () => {
		const log = new LogCollector();
		log.add(run(0, LOG_CAPACITY));
		log.add(run(LOG_CAPACITY - OVERLAP, LOG_CAPACITY));

		expect(log.entries).toEqual(run(0, 2 * LOG_CAPACITY - OVERLAP));
		expect(log.missed).toBe(0);
	});

	it('counts the entries that no snapshot showed', () => {
		const log = new LogCollector();
		log.add(run(0, 1));
		log.add(run(3, 2));

		expect(log.entries.map((seen) => seen.sequence)).toEqual([0, 3, 4]);
		expect(log.missed).toBe(2);
	});

	it('accepts the same snapshot twice', () => {
		const log = new LogCollector();
		log.add(run(0, 3));
		log.add(run(0, 3));

		expect(log.entries).toHaveLength(3);
	});

	it('rejects a snapshot over the capacity', () => {
		expect(() => new LogCollector().add(run(0, LOG_CAPACITY + 1))).toThrow('cap');
	});

	it('rejects a snapshot that skips a sequence', () => {
		expect(() => new LogCollector().add([entry(0), entry(2)])).toThrow('follows');
	});

	it('rejects an entry whose text changed', () => {
		const log = new LogCollector();
		log.add([entry(0, UPKEEP_TEXT)]);

		expect(() => log.add([entry(0, DRAW_TEXT)])).toThrow('changed');
	});

	it('rejects a log that goes back', () => {
		const log = new LogCollector();
		log.add(run(0, 3));

		expect(() => log.add(run(0, 2))).toThrow('went back');
		expect(() => log.add([])).toThrow('went back');
	});
});
