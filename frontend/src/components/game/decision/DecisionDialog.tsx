import { Fragment, useId, useState } from 'react';
import { useGameActions } from '@/hooks/useGameActions';
import { aboveGameControls } from '@/hooks/useHeightVariable';
import { hasModalDialog, useNumberShortcuts } from '@/hooks/useNumberShortcuts';
import { useOverlayFocus } from '@/hooks/useOverlayFocus';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import type { PendingDecisionInfo } from '@/types/api';
import { decisionSource } from './askingAbility';
import { ChooseModeView } from './ChooseModeView';
import { ResolvingSourceLine } from './ResolvingSourceLine';
import { ChooseNumberView } from './ChooseNumberView';
import { ChooseObjectsView } from './ChooseObjectsView';
import { DECISION_DIALOG_PADDING_PX } from './ConfirmBar';
import { decisionHelp } from './decisionNotes';
import { OrderObjectsView } from './OrderObjectsView';
import { mayQuestion, tidyPrompt } from './promptText';
import { useAskingAbility } from './useAskingAbility';
import { YesNoView } from './YesNoView';

const DIALOG_CONTROLS_FALLBACK_PX = 80;
const DIALOG_GAP_PX = 8;
/** Tall enough to show the top of a second row of cards above the confirm bar, which tells the player the list scrolls. */
const DIALOG_MAX_HEIGHT = '60vh';

interface DecisionDialogProps {
  pending?: PendingDecisionInfo;
  /** Which player this client plays. `undefined` while the seat is unknown. */
  playerId?: string;
}

export function DecisionDialog({ pending: pendingProp, playerId: playerIdProp }: DecisionDialogProps = {}) {
  const { answerDecision, error } = useGameActions();
  const players = useGameStore((state) => state.gameState?.players ?? []);
  const gameState = useGameStore((state) => state.gameState);
  const storePending = useGameStore((state) => state.gameState?.pendingDecision);
  const actionCount = useGameStore((state) => state.gameState?.actionCount);
  const storePlayerId = useLobbyStore((state) => state.playerId);
  const [submitting, setSubmitting] = useState(false);
  const promptId = useId();
  const askingAbility = useAskingAbility();

  const pending = pendingProp === undefined ? storePending : pendingProp;
  const playerId = playerIdProp === undefined ? storePlayerId ?? undefined : playerIdProp;
  const mine = pending && pending.playerId === playerId ? pending : undefined;
  // The server sets the next decision in the same action that answers this
  // one, so the dialog never unmounts in between. A new key per decision
  // stops a view from keeping the previous decision's picks, and moves
  // keyboard focus to the new question.
  const viewKey = mine ? `${actionCount}-${Object.keys(mine.decision)[0]}` : undefined;
  const dialogRef = useOverlayFocus<HTMLDivElement>({ active: mine !== undefined, stage: viewKey });
  useNumberShortcuts(dialogRef, hasModalDialog);

  if (!mine) return null;

  const answer = async (answer: Parameters<typeof answerDecision>[0]) => {
    setSubmitting(true);
    try {
      await answerDecision(answer);
    } finally {
      setSubmitting(false);
    }
  };

  const decision = mine.decision;
  const help = decisionHelp(mine.prompt);
  const source = decisionSource(mine, askingAbility);

  return (
    <div
      ref={dialogRef}
      tabIndex={-1}
      role="dialog"
      aria-modal="false"
      aria-label="Game decision"
      aria-describedby={promptId}
      className="decision-dialog"
      style={{
        position: 'absolute',
        left: '50%',
        bottom: aboveGameControls(DIALOG_CONTROLS_FALLBACK_PX, DIALOG_GAP_PX),
        transform: 'translateX(-50%)',
        zIndex: 70,
        width: 'min(620px, 80vw)',
        maxHeight: DIALOG_MAX_HEIGHT,
        overflowY: 'auto',
        padding: `${DECISION_DIALOG_PADDING_PX}px 16px`,
        background: 'var(--color-surface)',
        border: '1px solid var(--color-gold)',
        borderRadius: 'var(--radius)',
        boxShadow: '0 8px 32px rgba(0,0,0,0.6)',
      }}
    >
      {source && <ResolvingSourceLine name={source.name} abilityText={source.abilityText} />}
      <p id={promptId} style={{ margin: '0 0 12px', fontWeight: 600, lineHeight: 1.4 }}>{tidyPrompt(mayQuestion(mine.prompt, source?.abilityText))}</p>
      {help.note && (
        <p style={{ margin: '0 0 12px', fontSize: '0.85rem', color: 'var(--color-text-muted)', lineHeight: 1.4 }}>{help.note}</p>
      )}
      {error && (
        <p role="alert" style={{ margin: '0 0 12px', fontSize: '0.85rem', color: 'var(--color-danger-text, var(--color-danger))' }}>
          <span aria-hidden="true">⚠ </span>{error}
        </p>
      )}
      <Fragment key={viewKey}>
        {'yesNo' in decision && (
          <YesNoView
            submitting={submitting}
            onAnswer={(value) => answer({ yesNo: { value } })}
            yesLabel={help.yesLabel}
            noLabel={help.noLabel}
          />
        )}
        {'chooseObjects' in decision && (
          <ChooseObjectsView
            decision={decision.chooseObjects}
            players={players}
            gameState={gameState}
            viewerId={playerId}
            submitting={submitting}
            onAnswer={(targets) => answer({ chooseObjects: { targets } })}
          />
        )}
        {'chooseNumber' in decision && (
          <ChooseNumberView
            decision={decision.chooseNumber}
            submitting={submitting}
            onAnswer={(value) => answer({ chooseNumber: { value } })}
          />
        )}
        {'chooseMode' in decision && (
          <ChooseModeView
            decision={decision.chooseMode}
            sourceName={mine.sourceName}
            effectOrder={help.effectOrder}
            submitting={submitting}
            onAnswer={(indices) => answer({ chooseMode: { indices } })}
          />
        )}
        {'orderObjects' in decision && (
          <OrderObjectsView
            decision={decision.orderObjects}
            submitting={submitting}
            onAnswer={(objectIds) => answer({ orderObjects: { objectIds } })}
          />
        )}
      </Fragment>
    </div>
  );
}

/** The decision on the current game state, shown only to the player who answers it. */
export function PendingDecisionDialog() {
  const pending = useGameStore((state) => state.gameState?.pendingDecision);
  const playerId = useLobbyStore((state) => state.playerId);
  return <DecisionDialog pending={pending} playerId={playerId ?? undefined} />;
}
