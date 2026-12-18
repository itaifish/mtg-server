import type { GameLogEntry } from '@mtg-server/client';

/** The server keeps this many entries (EVENT_LOG_CAPACITY in event_log.rs). */
export const LOG_CAPACITY = 50;

const TURN_MARKER = /^Turn (\d+), (.+): /;

export interface TurnMarker {
	turn: number;
	playerName: string;
}

/**
 * The turn and the active player that a "Turn 3, Alice: upkeep step" entry
 * names. Undefined for any other entry.
 */
export function turnMarker(entry: GameLogEntry): TurnMarker | undefined {
	const match = TURN_MARKER.exec(entry.text ?? '');
	return match ? { turn: Number(match[1]), playerName: match[2] } : undefined;
}

/**
 * Joins the snapshots of a game's log that a driver reads into one log.
 * A snapshot holds only the latest entries, so the collector keeps each
 * entry the first time it sees it.
 */
export class LogCollector {
	private readonly collected: GameLogEntry[] = [];
	private readonly textBySequence = new Map<number, string>();
	private missedCount = 0;

	// Every entry seen so far, oldest first.
	get entries(): readonly GameLogEntry[] {
		return this.collected;
	}

	// Entries that left the server's log between two snapshots, so no
	// snapshot showed them.
	get missed(): number {
		return this.missedCount;
	}

	/**
	 * Adds the entries the collector has not seen. Throws when the snapshot
	 * breaks a rule of the log:
	 * - it holds at most `LOG_CAPACITY` entries;
	 * - each sequence is one more than the sequence before it;
	 * - an entry never changes its text;
	 * - the log never goes back to an older sequence.
	 */
	add(snapshot: GameLogEntry[]): void {
		if (snapshot.length > LOG_CAPACITY) {
			throw new Error(`the log holds ${snapshot.length} entries, over its ${LOG_CAPACITY} cap`);
		}
		snapshot.forEach((entry, index) => {
			const previous = snapshot[index - 1];
			if (previous && entry.sequence !== previous.sequence! + 1) {
				throw new Error(`sequence ${entry.sequence} follows sequence ${previous.sequence}`);
			}
		});

		const last = this.collected.at(-1);
		const newest = snapshot.at(-1);
		if (last && (!newest || newest.sequence! < last.sequence!)) {
			throw new Error(
				`the log went back from sequence ${last.sequence} to ${newest?.sequence ?? 'nothing'}`,
			);
		}
		for (const entry of snapshot) {
			const known = this.textBySequence.get(entry.sequence!);
			if (known !== undefined && known !== entry.text) {
				throw new Error(`sequence ${entry.sequence} changed from "${known}" to "${entry.text}"`);
			}
		}

		const nextSequence = last ? last.sequence! + 1 : 0;
		const fresh = snapshot.filter((entry) => entry.sequence! >= nextSequence);
		if (fresh.length > 0) {
			this.missedCount += fresh[0].sequence! - nextSequence;
			this.collected.push(...fresh);
			for (const entry of fresh) this.textBySequence.set(entry.sequence!, entry.text!);
		}
	}
}
