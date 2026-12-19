import { create } from 'zustand';
import { AutoPassMode, LegalActionType } from '../types/enums';
import type { GamePhase } from '../types/enums';
import type { SpellTarget } from '../types/actions';
import type { AbilityCostInfo, LegalAction, TargetCost, TargetRelation, TargetRequirement } from '../types/models';
import { PHASE_ORDER, loadPhaseStops, savePhaseStops } from '../utils/phaseStops';
import { canChooseTarget, isSameTarget, legalPrefix } from '../utils/targetLegality';
import { useGameStore } from './gameStore';
import type { GameState } from './gameStore';

export interface TargetingMode {
  actionType: LegalActionType;
  requiredTargets: number;
  selectedTargets: SpellTarget[];
  /**
   * The server's legal targets, one list for each target in order. With
   * them a target outside the list for its place is not added.
   */
  legalTargets?: SpellTarget[][];
  /** CR 115.1, 601.2c: for each target in order, the relation to an earlier target that restricts it. */
  relations?: (TargetRelation | undefined)[];
}

export interface ChatMessage {
  id: string;
  sender: string;
  text: string;
  timestamp: number;
}

/** CR 400.1, 404.1, 406.1: the graveyard of each player, and the shared exile zone. */
export type ViewedZone = 'myGraveyard' | 'opponentGraveyard' | 'exile';

export interface PendingCast {
  objectId: number;
  cardName: string;
  manaValue: number;
  manaCost?: string[];
  targetRequirements?: TargetRequirement[];
  /** The fewest of `targetRequirements` the player must choose. Absent when every target is required. */
  fewestTargets?: number;
  /** CR 601.2f: the costs that only some targets give. The player then chooses targets before paying. */
  targetCosts?: TargetCost[];
  /** The server's sentence about `targetCosts`, shown while the player chooses targets. */
  targetCostNote?: string;
  /** CR 702.103a: the creature the spell targets when it is cast with bestow. */
  bestowTarget?: TargetRequirement;
  /** Set when the player activates an ability of the object instead of casting it. */
  abilityIndex?: number;
  /** What the ability does, shown in place of the card name while paying. */
  abilityDescription?: string;
  /** The costs of the ability other than mana. */
  abilityCosts?: AbilityCostInfo[];
}

export interface UiState {
  selectedObjectId: number | null;
  hoveredObjectId: number | null;
  draggingObjectId: number | null;
  handOrder: number[];
  targetingMode: TargetingMode | null;
  pendingCast: PendingCast | null;
  manaAbilityIds: Set<number>;
  manaAbilityPicker: { objectId: number; abilities: LegalAction[] } | null;
  combatSelectionMode: 'attackers' | null;
  eligibleAttackerIds: Set<number>;
  declaredAttackerIds: Set<number>;
  mulliganCount: number;
  showSettings: boolean;
  showDeckBuilder: boolean;
  cameraPosition: 'default' | 'overhead' | 'closeup' | 'topdown';
  autoTapLands: boolean;
  autoPassPriority: boolean;
  autoPassMode: AutoPassMode;
  autoPassStopAtPhase: GamePhase | null;
  /** The public zone whose cards an overlay lists. */
  viewingZone: ViewedZone | null;
  chatMessages: ChatMessage[];
  /** CR 117.3c: keep priority after casting a spell, to respond to it. */
  holdPriority: boolean;
  /** The phases "pass to next stop" stops at, in turn order. Saved in the browser. */
  phaseStops: GamePhase[];
  showGameLog: boolean;
  /** Pass priority automatically when passing is the only thing the player can do. */
  autoPassWhenIdle: boolean;
  /**
   * The X the player picked while paying for the last spell. The server then
   * asks for X again as a decision, and that dialog starts at this value.
   */
  announcedX: number | null;
}

export interface UiActions {
  selectObject: (id: number) => void;
  deselectObject: () => void;
  hoverObject: (id: number) => void;
  unhoverObject: () => void;
  startDrag: (id: number) => void;
  endDrag: () => void;
  setHandOrder: (order: number[]) => void;
  enterTargetingMode: (config: Omit<TargetingMode, 'selectedTargets'>) => void;
  addTarget: (target: SpellTarget) => void;
  removeTarget: (target: SpellTarget) => void;
  exitTargetingMode: () => void;
  startCasting: (pending: PendingCast) => void;
  cancelCasting: () => void;
  setManaAbilityIds: (ids: Set<number>) => void;
  setManaAbilityPicker: (picker: { objectId: number; abilities: LegalAction[] } | null) => void;
  setCombatSelection: (mode: 'attackers' | null, eligibleIds?: Set<number>) => void;
  toggleDeclaredAttacker: (objectId: number) => void;
  clearDeclaredAttackers: () => void;
  toggleSettings: () => void;
  toggleDeckBuilder: () => void;
  setCameraPosition: (pos: UiState['cameraPosition']) => void;
  toggleAutoTapLands: () => void;
  toggleAutoPassPriority: () => void;
  setAutoPassMode: (mode: AutoPassMode, stopAtPhase?: GamePhase) => void;
  cancelAutoPass: () => void;
  setViewingZone: (zone: ViewedZone | null) => void;
  addChatMessage: (msg: ChatMessage) => void;
  toggleHoldPriority: () => void;
  togglePhaseStop: (phase: GamePhase) => void;
  toggleGameLog: () => void;
  toggleAutoPassWhenIdle: () => void;
  setAnnouncedX: (x: number | null) => void;
  /** Clears the state of one game. The phase stops the player chose stay. */
  reset: () => void;
}

const initialState: UiState = {
  selectedObjectId: null,
  hoveredObjectId: null,
  draggingObjectId: null,
  handOrder: [],
  targetingMode: null,
  pendingCast: null,
  manaAbilityIds: new Set<number>(),
  manaAbilityPicker: null,
  combatSelectionMode: null,
  eligibleAttackerIds: new Set<number>(),
  declaredAttackerIds: new Set<number>(),
  mulliganCount: 0,
  showSettings: false,
  showDeckBuilder: false,
  cameraPosition: 'default',
  autoTapLands: false,
  autoPassPriority: false,
  autoPassMode: AutoPassMode.NONE,
  autoPassStopAtPhase: null,
  viewingZone: null,
  chatMessages: [],
  holdPriority: false,
  phaseStops: loadPhaseStops(),
  showGameLog: true,
  autoPassWhenIdle: true,
  announcedX: null,
};

export const useUiStore = create<UiState & UiActions>()((set, get) => ({
  ...initialState,

  selectObject: (id) => set({ selectedObjectId: id }),
  deselectObject: () => set({ selectedObjectId: null }),
  hoverObject: (id) => set({ hoveredObjectId: id }),
  unhoverObject: () => set({ hoveredObjectId: null }),
  startDrag: (id) => set({ draggingObjectId: id }),
  endDrag: () => set({ draggingObjectId: null }),
  setHandOrder: (order) => set({ handOrder: order }),

  enterTargetingMode: (config) =>
    set({ targetingMode: { ...config, selectedTargets: [] } }),

  addTarget: (target) => {
    const { targetingMode } = get();
    if (!targetingMode || !canChooseTarget(targetingMode, target)) return;
    set({
      targetingMode: {
        ...targetingMode,
        selectedTargets: [...targetingMode.selectedTargets, target],
      },
    });
  },

  removeTarget: (target) => {
    const { targetingMode } = get();
    if (!targetingMode) return;
    set({
      targetingMode: {
        ...targetingMode,
        selectedTargets: legalPrefix(
          targetingMode.selectedTargets.filter((chosen) => !isSameTarget(chosen, target)),
          targetingMode.legalTargets,
          targetingMode.relations,
        ),
      },
    });
  },

  exitTargetingMode: () => set({ targetingMode: null }),
  startCasting: (pending) => set({ pendingCast: pending }),
  cancelCasting: () => set({ pendingCast: null, manaAbilityIds: new Set<number>(), manaAbilityPicker: null }),
  setManaAbilityIds: (ids) => set({ manaAbilityIds: ids }),
  setManaAbilityPicker: (picker) => set({ manaAbilityPicker: picker }),
  setCombatSelection: (mode, eligibleIds) =>
    set({ combatSelectionMode: mode, eligibleAttackerIds: eligibleIds ?? new Set<number>() }),
  toggleDeclaredAttacker: (objectId) =>
    set((s) => {
      const next = new Set(s.declaredAttackerIds);
      if (next.has(objectId)) next.delete(objectId);
      else next.add(objectId);
      return { declaredAttackerIds: next };
    }),
  clearDeclaredAttackers: () =>
    set({ declaredAttackerIds: new Set<number>(), combatSelectionMode: null, eligibleAttackerIds: new Set<number>() }),
  toggleSettings: () => set((s) => ({ showSettings: !s.showSettings })),
  toggleDeckBuilder: () => set((s) => ({ showDeckBuilder: !s.showDeckBuilder })),
  setCameraPosition: (pos) => set({ cameraPosition: pos }),
  toggleAutoTapLands: () => set((s) => ({ autoTapLands: !s.autoTapLands })),
  toggleAutoPassPriority: () => set((s) => ({ autoPassPriority: !s.autoPassPriority })),
  setAutoPassMode: (mode: AutoPassMode, stopAtPhase?: GamePhase) => set({ autoPassMode: mode, autoPassPriority: mode !== AutoPassMode.NONE, autoPassStopAtPhase: stopAtPhase ?? null }),
  cancelAutoPass: () => set({ autoPassMode: AutoPassMode.NONE, autoPassPriority: false, autoPassStopAtPhase: null }),
  setViewingZone: (zone) => set({ viewingZone: zone }),
  addChatMessage: (msg) => set((s) => ({ chatMessages: [...s.chatMessages, msg] })),
  toggleHoldPriority: () => set((s) => ({ holdPriority: !s.holdPriority })),
  togglePhaseStop: (phase) => {
    const current = get().phaseStops;
    const phaseStops = PHASE_ORDER.filter((p) => (p === phase ? !current.includes(p) : current.includes(p)));
    savePhaseStops(phaseStops);
    set({ phaseStops });
  },
  toggleGameLog: () => set((s) => ({ showGameLog: !s.showGameLog })),
  toggleAutoPassWhenIdle: () => set((s) => ({ autoPassWhenIdle: !s.autoPassWhenIdle })),
  setAnnouncedX: (announcedX) => set({ announcedX }),
  reset: () => set((s) => ({ ...initialState, phaseStops: s.phaseStops, autoPassWhenIdle: s.autoPassWhenIdle })),
}));

/** Every player always has these, so they do not mean that the player has a decision to make. */
const ALWAYS_AVAILABLE_ACTIONS: ReadonlySet<LegalActionType> = new Set([
  LegalActionType.PASS_PRIORITY,
  LegalActionType.CONCEDE,
]);

/**
 * Turns the auto-pass indicator off when the server has stopped passing for
 * the player:
 *
 * - the game reached the phase that "pass until phase" was waiting for, or
 * - the server offers the player an action other than pass and concede.
 */
function endAutoPassWhenServerStops(game: GameState, previous: GameState): void {
  const ui = useUiStore.getState();
  if (ui.autoPassMode === AutoPassMode.NONE && !ui.autoPassPriority) return;

  const reachedStopPhase =
    game.gameState !== previous.gameState &&
    ui.autoPassMode === AutoPassMode.UNTIL_PHASE &&
    ui.autoPassStopAtPhase !== null &&
    game.gameState?.phase === ui.autoPassStopAtPhase;

  const hasDecision =
    game.legalActions !== previous.legalActions &&
    game.legalActions.some((action) => !ALWAYS_AVAILABLE_ACTIONS.has(action.actionType));

  if (reachedStopPhase || hasDecision) {
    ui.cancelAutoPass();
  }
}

useGameStore.subscribe(endAutoPassWhenServerStops);
