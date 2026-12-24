import type {
  AutoPassMode,
  GameFormat,
  GamePhase,
  GameStatus,
  MatchLength,
  MatchStatus,
  PlayOrDraw,
  TimeBank,
} from './enums';
import type { ActionInput, SpellTarget } from './actions';
import type { DecklistEntry, LegalAction, PlayerInfo } from './models';

export interface CreateGameRequest {
  format: GameFormat;
  gameName: string;
  playerName: string;
  decklist: DecklistEntry[];
  sideboard?: DecklistEntry[];
  /** Without it the game has no clock. */
  timeBank?: TimeBank;
  /** Makes the game the first game of a match. */
  matchLength?: MatchLength;
  /** Seats the trained bot as the opponent and starts the game. */
  botOpponent?: BotOpponentDeck;
}

/** The deck the trained bot plays. */
export interface BotOpponentDeck {
  decklist: DecklistEntry[];
  sideboard?: DecklistEntry[];
}

export interface GetBotOpponentResponse {
  available: boolean;
  /** Why the server offers no bot. Absent when it offers one. */
  unavailableReason?: string;
  /** The ids of the preset decks the bot was trained on. It plays any other deck too. */
  trainedDeckIds: string[];
}

export interface CreateGameResponse {
  gameId: string;
  playerId: string;
  /** Secret. The API client keeps it and sends it with later requests for this player. */
  playerToken: string;
  /** Set when the game is the first game of a match. */
  matchId?: string;
}

export interface JoinGameRequest {
  gameId: string;
  playerName: string;
  decklist: DecklistEntry[];
  sideboard?: DecklistEntry[];
}

export interface JoinGameResponse {
  playerId: string;
  /** Secret. The API client keeps it and sends it with later requests for this player. */
  playerToken: string;
  /** Set when the game is the first game of a match. */
  matchId?: string;
}

export interface SetReadyRequest {
  gameId: string;
  playerId: string;
  ready: boolean;
}

export interface SetReadyResponse {
  gameId: string;
  allReady: boolean;
  status: GameStatus;
}

export interface GetGameStateRequest {
  gameId: string;
  /** The player to view the game as. Without it the response has no hand. */
  playerId?: string;
  /** The actionCount of the state this client already holds. */
  knownActionCount?: number;
}

/** CR 122.1: the sorts of counter. The four after NAMED record a choice or a linked card. */
export type CounterKind =
  | 'POWER_TOUGHNESS'
  | 'KEYWORD'
  | 'SHIELD'
  | 'STUN'
  | 'LOYALTY'
  | 'DEFENSE'
  | 'FINALITY'
  | 'NAMED'
  | 'CHOSEN_COLOR'
  | 'CHOSEN_NAME'
  | 'CHOSEN_NUMBER'
  | 'LINKED_CARD';

export interface CounterInfo {
  /** The server's internal form. Read only when `kind` is absent, from a server older than the field. */
  counterType: string;
  count: number;
  kind?: CounterKind;
  /** The counter as a player reads it, or the recorded choice itself for the CHOSEN kinds. */
  label?: string;
  /** CR 122.1a: for POWER_TOUGHNESS, the change to power one counter gives. */
  powerDelta?: number;
  /** CR 122.1a: for POWER_TOUGHNESS, the change to toughness one counter gives. */
  toughnessDelta?: number;
  /** CR 105.4: for CHOSEN_COLOR. */
  chosenColor?: CardColor;
}

export interface PermanentInfo {
  objectId: number;
  name: string;
  oracleId?: string;
  controller: string;
  owner: string;
  cardTypes: string[];
  subtypes: string[];
  power?: number;
  toughness?: number;
  effectivePower?: number;
  effectiveToughness?: number;
  tapped: boolean;
  summoningSick: boolean;
  damageMarked: number;
  counters: CounterInfo[];
  /** CR 306.5c: loyalty counters on a planeswalker. */
  loyalty?: number;
  keywords: string[];
  /** CR 105.1, 105.2: the colors after continuous effects. Absent from a server older than the field. */
  colors?: CardColor[];
  /** CR 708.5: the card a face-down permanent is. The server sets it only for the player who controls the permanent. */
  faceDownCard?: CardInfo;
}

export interface CardInfo {
  objectId: number;
  name: string;
  oracleId: string;
  cardTypes: string[];
  /** One CR 107.4 symbol per entry, for example ["{1}", "{R}"]. */
  manaCost?: string[];
  manaValue: number;
  /** CR 604.3: set for a card with a power. Absent from a server older than the field. */
  effectivePower?: number;
  /** CR 604.3: set for a card with a toughness. Absent from a server older than the field. */
  effectiveToughness?: number;
  /** CR 122.1: counters on a card outside the battlefield, such as time counters on a suspended card (CR 702.62b). */
  counters?: CounterInfo[];
}

export interface PlayerZoneEntry {
  playerId: string;
  cards: CardInfo[];
}

export interface StackEntryInfo {
  name: string;
  controller: string;
  objectId?: number;
  oracleId?: string;
  abilityText?: string;
  targets?: SpellTarget[];
  /** CR 604.3: set for a spell with a power. Absent from a server older than the field. */
  effectivePower?: number;
  /** CR 604.3: set for a spell with a toughness. Absent from a server older than the field. */
  effectiveToughness?: number;
}

export interface PlayerClockInfo {
  playerId: string;
  remainingMillis: number;
}

export interface GameClockInfo {
  players: PlayerClockInfo[];
  /** The player whose time is running. */
  runningPlayerId?: string;
  /** The player who lost on time. */
  timedOutPlayerId?: string;
}

export interface GetGameStateResponse {
  gameId: string;
  status: GameStatus;
  players: PlayerInfo[];
  turnNumber: number;
  actionCount: number;
  phase?: GamePhase;
  landsPlayedThisTurn?: number;
  priorityPlayerId?: string;
  activePlayerId?: string;
  playOrderChooserId?: string;
  battlefield?: PermanentInfo[];
  hand?: CardInfo[];
  graveyards?: PlayerZoneEntry[];
  exile?: CardInfo[];
  command?: CardInfo[];
  stack?: StackEntryInfo[];
  combat?: CombatInfo;
  /** Present only for the player who must answer it. */
  pendingDecision?: PendingDecisionInfo;
  /** Who must answer the pending decision and its kind, for every viewer. Absent from a server older than the field. */
  awaitingDecision?: AwaitingDecisionInfo;
  /** @deprecated The server sends `pendingDecision`; kept for older panels. */
  pendingChoice?: PendingChoiceInfo;
}

/** The member of `Decision` that a pending decision is. */
export type DecisionKind = 'YES_NO' | 'CHOOSE_OBJECTS' | 'CHOOSE_NUMBER' | 'CHOOSE_MODE' | 'ORDER_OBJECTS';

export interface AwaitingDecisionInfo {
  playerId: string;
  kind: DecisionKind;
}

/** @deprecated Use PendingDecisionInfo. */
export type ChoiceType = 'YES_NO' | 'PICK_ONE' | 'CHOOSE_OBJECTS';

/** @deprecated Use PendingDecisionInfo. */
export interface PendingChoiceInfo {
  playerId: string;
  prompt: string;
  choiceType: ChoiceType;
}

/** The decision waiting for `playerId`. Exactly one member of `decision` is set. */
export interface PendingDecisionInfo {
  playerId: string;
  prompt: string;
  decision: Decision;
  /** The card whose spell or ability asks. Absent from a server older than the field. */
  sourceName?: string;
}

export type Decision =
  | { yesNo: YesNoDecision }
  | { chooseObjects: ChooseObjectsDecision }
  | { chooseNumber: ChooseNumberDecision }
  | { chooseMode: ChooseModeDecision }
  | { orderObjects: OrderObjectsDecision };

export type YesNoDecision = Record<string, never>;

export interface ChooseObjectsDecision {
  min: number;
  max: number;
  /** Players and objects in any zone that the answer may name. */
  legalTargets: SpellTarget[];
  /** Card details the decider may see, including revealed hidden-zone cards. */
  cards: CardInfo[];
  revealHidden: boolean;
  allowRepeats: boolean;
}

export interface ChooseNumberDecision {
  min: number;
  max: number;
}

export interface ChooseModeDecision {
  min: number;
  max: number;
  options: DecisionModeOption[];
}

export interface DecisionModeOption {
  label: string;
}

export interface OrderObjectsDecision {
  objectIds: number[];
  cards: CardInfo[];
}

export interface CombatInfo {
  attackers: CombatAttackerInfo[];
  blockers: CombatBlockerInfo[];
}

export interface CombatAttackerInfo {
  objectId: number;
  targetPlayerId: string;
  targetPlaneswalkerId?: number;
  name?: string;
}

export interface CombatBlockerInfo {
  objectId: number;
  blockingId: number;
}

export interface SubmitActionRequest {
  gameId: string;
  playerId: string;
  action: ActionInput;
  holdPriority?: boolean;
  /** The `actionCount` the client acted on. The server rejects the action when the game has moved on. */
  expectedActionCount?: number;
}

export interface SubmitActionResponse {
  gameId: string;
  actionCount: number;
  status: GameStatus;
}

export interface GetLegalActionsRequest {
  gameId: string;
  playerId: string;
  /** The actionCount of the legal actions this client already holds. */
  knownActionCount?: number;
}

export interface GetLegalActionsResponse {
  gameId: string;
  actions: LegalAction[];
  /** The game's `actionCount` when the server computed `actions`. */
  actionCount: number;
  /** Present only for the player who must answer the pending decision. */
  pendingDecision?: PendingDecisionInfo;
  /** True when the server omitted the actions this client already holds. */
  notModified?: boolean;
}

export interface PingResponse {
  status: string;
}

export interface ListGamesRequest {
  status?: GameStatus;
  search?: string;
  limit?: number;
  offset?: number;
}

export interface ListGamesResponse {
  games: GameSummaryResponse[];
}

export interface GameSummaryResponse {
  gameId: string;
  name: string;
  status: GameStatus;
  playerCount: number;
  format: GameFormat;
}

export interface LeaveGameRequest {
  gameId: string;
  playerId: string;
}

export interface LeaveGameResponse {
  gameId: string;
  playersRemaining: number;
}

export interface GameLogEntry {
  /** Grows by one with each new entry. */
  sequence: number;
  text: string;
}

export interface GetGameStateResponse {
  /** The latest game events, oldest first. Every viewer gets the same list. */
  recentEvents?: GameLogEntry[];
  /** True when the server omitted the state this client already holds. */
  notModified?: boolean;
  /** Present when the game has a time bank. */
  clock?: GameClockInfo;
  /** How the server passes priority for the player whose token the request carries. */
  autoPass?: AutoPassMode;
}

export type CardColor = 'WHITE' | 'BLUE' | 'BLACK' | 'RED' | 'GREEN';

export interface CardFace {
  name: string;
  typeLine: string;
  oracleText: string;
  /** CR 107.4 notation, for example "{1}{R}". Empty for a land. */
  manaCost: string;
  colors: CardColor[];
  power?: string;
  toughness?: string;
  loyalty?: string;
}

export interface CardData extends CardFace {
  oracleId: string;
  imageUrl: string;
  /** Both faces of a split or double-faced card, front face first. */
  faces: CardFace[];
}

export interface GetCardResponse {
  card: CardData;
}

export interface ImplementedCard {
  name: string;
  /** One line: mana cost, type line and power/toughness or loyalty. */
  summary: string;
}

export interface ListImplementedCardsRequest {
  limit?: number;
  offset?: number;
}

export interface ListImplementedCardsResponse {
  cards: ImplementedCard[];
  totalCount: number;
  nextOffset?: number;
}

export interface MatchGame {
  gameNumber: number;
  gameId: string;
  finished: boolean;
  /** Missing while the game runs, and when it ended in a draw. */
  winnerId?: string;
}

export interface MatchPlayer {
  playerId: string;
  name: string;
  wins: number;
  deckSubmitted: boolean;
}

export interface MatchDeck {
  decklist: DecklistEntry[];
  sideboard: DecklistEntry[];
}

export interface MatchView {
  matchId: string;
  length: MatchLength;
  status: MatchStatus;
  players: MatchPlayer[];
  games: MatchGame[];
  /** The game being played, or the last game when no game is running. */
  currentGameId: string;
  /** The player who picks play or draw for the next game. */
  playOrderChooser?: string;
  playOrDraw?: PlayOrDraw;
  /** Missing until the match ends, and when it ended in a draw. */
  winnerId?: string;
  /** CR 104.3a: the player who conceded the match. Missing when it ended on games won or in a draw. */
  concededBy?: string;
  /** The deck of the player whose token came with the request. */
  yourDeck?: MatchDeck;
  /** When the time to sideboard for the next game runs out. */
  sideboardingDeadline?: string;
}

export interface MatchResponse {
  match: MatchView;
}

export interface SubmitMatchDeckRequest {
  matchId: string;
  /** Any game of the match, to find the player's token. */
  gameId: string;
  playerId: string;
  deck: MatchDeck;
}

export interface ChoosePlayOrDrawRequest {
  matchId: string;
  gameId: string;
  playerId: string;
  choice: PlayOrDraw;
}

export interface ConcedeMatchRequest {
  matchId: string;
  gameId: string;
  playerId: string;
}

export interface OfferRematchRequest {
  /** The finished game, or the last game of its finished match. */
  gameId: string;
  playerId: string;
  /** The lobby this player opened. Missing reads the recorded lobby. */
  rematchGameId?: string;
  /** This player's id in `rematchGameId`. The server gives a player a new id in each game. */
  lobbyPlayerId?: string;
}

export interface OfferRematchResponse {
  /** The lobby the server holds for the rematch, while it waits for players. */
  rematchGameId?: string;
}
