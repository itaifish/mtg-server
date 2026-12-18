import { useId, useState } from 'react';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { showsSummoningSickness } from '@/utils/summoningSickness';
import { counterInfoLabel, counterLabels, countersBesidesLoyalty, isPowerToughnessCounter } from '@/utils/counterLabel';
import type { CardInfo, CombatInfo, GetGameStateResponse, PermanentInfo } from '@/types/api';
import { faceDownCardFor, faceDownLabel, isFaceDown, isToken } from '@/utils/faceDown';

export const TABLE_SUMMARY_LABEL = 'Table as text';
const FACE_DOWN_DETAIL = 'face down';
const EXPANDED_MARK = '▾';
const COLLAPSED_MARK = '▸';

interface SummaryRow {
  objectId: number;
  name: string;
  details: string[];
}

interface SummaryGroup {
  title: string;
  rows: SummaryRow[];
}

function handRow(card: CardInfo): SummaryRow {
  return { objectId: card.objectId, name: card.name, details: card.manaCost?.length ? [card.manaCost.join('')] : [] };
}

const EXILE_TITLE = 'Exile';
const COMMAND_ZONE_TITLE = 'Command zone';

/** CR 122.1: a card in exile or the command zone, with the counters on it, such as time counters (CR 702.62b). */
function zoneRow(card: CardInfo): SummaryRow {
  return { objectId: card.objectId, name: card.name, details: counterLabels(card.counters) };
}

const ONE_COUNTER = 1;
const COUNTER_NOUN = { one: 'counter', many: 'counters' } as const;

/** "1 +1/+1 counter" or "2 -1/-1 counters": the number of counters, then what one of them does. */
function counterText(counter: PermanentInfo['counters'][number]): string | undefined {
  if (!isPowerToughnessCounter(counter)) return counterInfoLabel(counter);
  const each = counterInfoLabel({ ...counter, count: ONE_COUNTER });
  return each && `${counter.count} ${each} ${counter.count === ONE_COUNTER ? COUNTER_NOUN.one : COUNTER_NOUN.many}`;
}

function faceDownDetail(permanent: PermanentInfo, viewerId: string | null): string {
  if (!isFaceDown(permanent)) return '';
  const hidden = faceDownCardFor(permanent, viewerId);
  return hidden ? faceDownLabel(hidden) : FACE_DOWN_DETAIL;
}

function permanentRow(
  permanent: PermanentInfo,
  battlefield: readonly PermanentInfo[],
  combat: CombatInfo | undefined,
  viewerId: string | null,
): SummaryRow {
  const power = permanent.effectivePower ?? permanent.power;
  const toughness = permanent.effectiveToughness ?? permanent.toughness;
  const blocked = combat?.blockers?.find((blocker) => blocker.objectId === permanent.objectId);
  const blockedName = blocked && battlefield.find((candidate) => candidate.objectId === blocked.blockingId)?.name;
  const details = [
    power != null && toughness != null ? `${power}/${toughness}` : '',
    permanent.loyalty != null ? `loyalty ${permanent.loyalty}` : '',
    permanent.tapped ? 'tapped' : '',
    showsSummoningSickness(permanent) ? 'summoning sick' : '',
    combat?.attackers?.some((attacker) => attacker.objectId === permanent.objectId) ? 'attacking' : '',
    blocked ? `blocking ${blockedName ?? 'an attacker'}` : '',
    permanent.damageMarked > 0 ? `${permanent.damageMarked} damage` : '',
    ...(permanent.loyalty != null ? countersBesidesLoyalty(permanent.counters) : permanent.counters ?? [])
      .map((counter) => counterText(counter) ?? ''),
    isToken(permanent) ? 'token' : '',
    faceDownDetail(permanent, viewerId),
  ].filter((detail) => detail !== '');
  return { objectId: permanent.objectId, name: permanent.name, details };
}

function summaryGroups(gameState: GetGameStateResponse, playerId: string | null): SummaryGroup[] {
  const battlefield = gameState.battlefield ?? [];
  const seated = gameState.players.some((player) => player.playerId === playerId);
  const hand: SummaryGroup[] = seated ? [{ title: 'Your hand', rows: (gameState.hand ?? []).map(handRow) }] : [];
  const ordered = [...gameState.players].sort((a, b) => Number(b.playerId === playerId) - Number(a.playerId === playerId));
  return [
    ...hand,
    ...ordered.map((player) => ({
      title: player.playerId === playerId ? 'Your battlefield' : `${player.name}'s battlefield`,
      rows: battlefield
        .filter((permanent) => permanent.controller === player.playerId)
        .map((permanent) => permanentRow(permanent, battlefield, gameState.combat, playerId)),
    })),
    ...[
      { title: EXILE_TITLE, cards: gameState.exile ?? [] },
      { title: COMMAND_ZONE_TITLE, cards: gameState.command ?? [] },
    ]
      .filter((zone) => zone.cards.length > 0)
      .map((zone) => ({ title: zone.title, rows: zone.cards.map(zoneRow) })),
  ];
}

/**
 * WCAG 1.1.1 and 2.1.1: the 3D table is a picture, so this lists the same
 * cards as text. Each card is a button that opens the card preview, which
 * reads the card's rules text. It is closed until the player opens it, and it
 * sits in the corner of the table, so the table keeps its size.
 */
export function TableSummary() {
  const gameState = useGameStore((s) => s.gameState);
  const playerId = useLobbyStore((s) => s.playerId);
  const selectObject = useUiStore((s) => s.selectObject);
  const [expanded, setExpanded] = useState(false);
  const panelId = useId();

  if (!gameState) return null;

  return (
    <div className="table-summary">
      <button
        type="button"
        aria-expanded={expanded}
        aria-controls={expanded ? panelId : undefined}
        onClick={() => setExpanded(!expanded)}
        style={{
          display: 'inline-flex', alignItems: 'center', gap: '6px', padding: '4px 10px',
          background: 'var(--color-surface)', color: 'var(--color-text)',
          border: '1px solid var(--color-control-border, var(--color-border))', borderRadius: 'var(--radius)',
          fontSize: '0.75rem', fontWeight: 700, cursor: 'pointer',
        }}
      >
        <span>{TABLE_SUMMARY_LABEL}</span>
        <span aria-hidden="true">{expanded ? EXPANDED_MARK : COLLAPSED_MARK}</span>
      </button>
      {expanded && (
        <div id={panelId} role="region" aria-label={TABLE_SUMMARY_LABEL} className="table-summary-panel focus-inside">
          {summaryGroups(gameState, playerId).map((group) => (
            <div key={group.title} role="group" aria-label={group.title} style={{ marginBottom: '8px' }}>
              <div style={{ fontWeight: 700, marginBottom: '4px' }}>{group.title} ({group.rows.length})</div>
              {group.rows.length === 0 ? (
                <div style={{ color: 'var(--color-text-muted)' }}>No cards</div>
              ) : (
                <ul>
                  {group.rows.map((row) => (
                    <li key={row.objectId}>
                      <button
                        type="button"
                        aria-label={`Show ${row.name}`}
                        onClick={() => selectObject(row.objectId)}
                        style={{
                          padding: '2px 8px', background: 'var(--color-bg-secondary)', color: 'var(--color-text)',
                          border: '1px solid var(--color-control-border, var(--color-border))', borderRadius: 'var(--radius)',
                          cursor: 'pointer', textAlign: 'left',
                        }}
                      >
                        {row.name}
                      </button>
                      {row.details.length > 0 && <span> {row.details.join(', ')}</span>}
                    </li>
                  ))}
                </ul>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
