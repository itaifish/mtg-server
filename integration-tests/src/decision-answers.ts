import type {
	ChooseModeDecision,
	ChooseNumberDecision,
	ChooseObjectsDecision,
	Decision,
	MakeChoiceAction,
	OrderObjectsDecision,
	YesNoDecision,
} from '@mtg-server/client';

/**
 * Declining an optional effect never puts a player in a worse spot than the
 * test set up, so it is the default answer to every yes/no question.
 */
const SAFE_YES_NO_ANSWER = false;

interface DecisionsByKind {
	yesNo: YesNoDecision;
	chooseObjects: ChooseObjectsDecision;
	chooseNumber: ChooseNumberDecision;
	chooseMode: ChooseModeDecision;
	orderObjects: OrderObjectsDecision;
}

type DecisionKind = keyof DecisionsByKind;

type AnswerBuilders = {
	[K in DecisionKind]: (decision: DecisionsByKind[K]) => MakeChoiceAction;
};

const ANSWER_BUILDERS = {
	yesNo: () => ({ yesNo: { value: SAFE_YES_NO_ANSWER } }),
	// A discard takes the first cards offered. With allowRepeats each pick is
	// one point of combat damage, so every point goes to the first blocker.
	chooseObjects: (decision: ChooseObjectsDecision) => {
		const count = decision.min ?? 0;
		const legal = decision.legalTargets ?? [];
		const targets = decision.allowRepeats
			? Array.from({ length: count }, () => legal[0])
			: legal.slice(0, count);
		return { chooseObjects: { targets } };
	},
	chooseNumber: (decision: ChooseNumberDecision) => ({
		chooseNumber: { value: decision.min ?? 0 },
	}),
	chooseMode: (decision: ChooseModeDecision) => ({
		chooseMode: { indices: Array.from({ length: decision.min ?? 0 }, (_, index) => index) },
	}),
	orderObjects: (decision: OrderObjectsDecision) => ({
		orderObjects: { objectIds: decision.objectIds ?? [] },
	}),
} as const satisfies AnswerBuilders;

function answerAs<K extends DecisionKind>(
	decision: Decision,
	kind: K,
): MakeChoiceAction | undefined {
	const builders: AnswerBuilders = ANSWER_BUILDERS;
	const value = decision[kind] as DecisionsByKind[K] | undefined;
	return value === undefined ? undefined : builders[kind](value);
}

/** The deterministic answer a test gives a decision it does not care about. */
export function defaultAnswer(decision: Decision): MakeChoiceAction {
	for (const kind of Object.keys(ANSWER_BUILDERS) as DecisionKind[]) {
		const answer = answerAs(decision, kind);
		if (answer) return answer;
	}
	throw new Error(`no default answer for decision ${JSON.stringify(decision)}`);
}
