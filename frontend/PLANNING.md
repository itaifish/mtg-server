# MTG Frontend: Planning

## Overview

Magic: The Gathering game client. Ships as a desktop app via Tauri v2, with a web browser build. Connects to the mtg-server Rust backend through its REST API.

The client plays every server deck (the deck table in [PLANNING.md](../PLANNING.md#target-decks)), in single games and best-of-three matches, with sideboarding, time banks, rematches, invite links and a spectator page.

### Stack

| Library | Version | Purpose |
|---------|---------|---------|
| React | 19 | UI framework |
| TypeScript | 5.7 (strict) | Type safety, zero `any` |
| Vite | 6 | Build tool, HMR |
| Tauri | 2 | Desktop shell, native file I/O |
| react-three-fiber | 9 | 3D card rendering and battlefield |
| @react-three/drei | 10 | R3F helpers (Text, OrbitControls) |
| @react-spring/three | 10 | Physics-based animations |
| zustand | 5 | Lightweight state management |
| react-router-dom | 7 | Client-side routing |
| vitest | 3 | Unit tests |
| @playwright/test | 1.66 | Browser tests |

## Theme System

Swappable theme engine controlling CSS variables, 3D scene properties, and layout overrides.

### Architecture

```
ThemeProvider (React Context)
├── Injects CSS custom properties on :root  (colors, fonts)
├── Injects <style> tag for cssOverrides    (layout hacks per theme)
├── Persists theme ID via StorageService
└── Exposes useTheme() hook for 3D scene values

Theme interface
├── colors      → CSS vars (--color-bg, --color-accent, etc.)
├── typography  → font families, weights
├── layout      → border radius, width, style
├── scene       → Three.js: table color, lighting, card materials, glow colors
├── particles   → damage/heal particle colors
└── cssOverrides → raw CSS string for theme-specific layout hacks
```

### Available Themes

| Theme | ID | Description |
|-------|-----|-------------|
| Classic Dark | `default` | Original dark blue/gold look |
| Cubist Avant-Garde | `picasso` | Picasso-inspired: burnt orange accent, geometric fonts, double borders, skewed buttons, terracotta table, dramatic lighting, asymmetric panels |
| Shattered Glass | `shattered` | Stained glass smashed and reassembled: neon light through cracks, fragments at odd angles |

### Adding a New Theme

1. Create `src/theme/myTheme.ts` implementing the `Theme` interface
2. Add it to the `themes` array in `ThemeProvider.tsx`
3. It appears in the settings dropdown.

### What Themes Control

| Layer | Properties |
|-------|-----------|
| CSS | 20+ custom properties (colors, fonts, overlay) |
| Layout | Border radius, width, style (solid/double/dashed) |
| 3D Scene | Table surface color, ambient/directional light intensity |
| Cards | Face colors per MTG color, back color, glow colors, text colors |
| Particles | Damage color, heal color array |
| CSS Overrides | Arbitrary CSS for skewed buttons, asymmetric borders, rotated zones, etc. |

## Architecture Decisions

| Choice | Rationale |
|---|---|
| Tauri v2 over Electron | Smaller binary, Rust backend for file I/O, mobile support |
| R3F over plain Three.js | Declarative 3D in React; component model for cards, zones |
| zustand over Redux | Minimal boilerplate; perfect for single-store game state |
| react-spring | Smooth card animations; integrates with R3F via @react-spring/three |
| Storage abstraction | `StorageService` interface with Tauri/Web implementations; auto-detects runtime |
| Named exports only | Consistent imports, better tree-shaking, easier refactoring |

## Architecture Summary

```
frontend/
├── src/
│   ├── types/              # Domain types mirroring the Smithy model
│   ├── api/
│   │   ├── client.ts       # MtgApiClient: typed fetch wrapper, one method per operation
│   │   ├── playerTokens.ts # Player tokens in localStorage for 24 hours
│   │   ├── devProxy.ts     # Vite dev proxy path, so the browser avoids CORS
│   │   └── hooks.tsx       # ApiClientProvider context, useApiClient hook
│   ├── theme/              # Theme engine and the three themes
│   ├── services/           # StorageService (Tauri or web), card image cache
│   ├── stores/             # zustand: gameStore (polling), lobbyStore, uiStore, toastStore
│   ├── hooks/              # useGameActions, useCardImage, shortcuts, focus, reduced motion
│   ├── utils/              # Preset decks, deck validation, mana payment, attackers, turn hints
│   ├── components/
│   │   ├── shared/         # Button, Input, Select, Modal, ErrorBanner, LoadingSpinner
│   │   ├── lobby/          # LobbyPage, CreateGameForm, DeckPicker, GameList, WaitingRoom,
│   │   │                   # invite and watch links, resume, rematch
│   │   ├── match/          # MatchPanel, MatchScore, SideboardingScreen, countdown
│   │   ├── spectate/       # SpectatePage at /games/:gameId/watch
│   │   ├── game/           # GamePage, ActionBar, casting, combat, mana, stack, log,
│   │   │   │               # mulligan, game over, turn guide, hotkeys, idle auto-pass
│   │   │   ├── clock/      # ChessClock for time banks
│   │   │   └── decision/   # DecisionDialog and one view per decision kind
│   │   ├── game3d/         # R3F board, Card3D, zones, animations, camera
│   │   ├── deckbuilder/    # DeckBuilderPage and CardSearch
│   │   └── settings/       # SettingsPanel
│   ├── test/               # Vitest setup and the axe accessibility helper
│   └── styles/global.css
├── e2e/                    # Playwright specs and run-local.sh
├── src-tauri/              # Tauri v2 backend (Rust)
│   ├── tauri.conf.json     # App config (1280x800, devUrl, frontendDist)
│   ├── capabilities/       # Permissions: fs appdata read and write, dialog
│   └── src/lib.rs          # 6 Tauri commands
└── package.json
```

Routes (`src/App.tsx`): `/` is the lobby, `/game/:gameId` the game, `/games/:gameId/watch` the spectator page and `/deckbuilder` the deck builder.

## Tauri Integration

### Storage Abstraction

The `StorageService` interface provides platform-agnostic persistence:

```
┌─────────────────────────────────────────┐
│           StorageService                │
│  saveDeck / loadDeck / listDecks        │
│  deleteDeck / saveSettings / loadSettings│
└──────────┬──────────────┬───────────────┘
           │              │
    ┌──────▼──────┐ ┌────▼────────────┐
    │   Tauri     │ │      Web        │
    │ invoke()    │ │  localStorage   │
    │ → Rust I/O  │ │  (prefixed keys)│
    └─────────────┘ └─────────────────┘
```

- `isTauri()` detects runtime via `window.__TAURI_INTERNALS__`
- `TauriStorageService` uses dynamic `import('@tauri-apps/api/core')` to avoid web failures
- `WebStorageService` uses localStorage with `mtg-deck-` / `mtg-settings` prefixes
- Factory `createStorageService()` returns the appropriate implementation

### Rust Commands (src-tauri/src/lib.rs)

| Command | Args | Returns | Storage |
|---------|------|---------|---------|
| `save_deck` | name, content | `()` | AppData/decks/{name}.deck |
| `load_deck` | name | `String` | AppData/decks/{name}.deck |
| `list_decks` | none | `Vec<String>` | AppData/decks/*.deck |
| `delete_deck` | name | `()` | AppData/decks/{name}.deck |
| `save_settings` | content | `()` | AppData/settings.json |
| `load_settings` | none | `String` | AppData/settings.json |

All commands use the platform-appropriate AppData directory and create directories on first use.

### Getting Started (New Devs)

```bash
cd frontend
npm ci --legacy-peer-deps
```

**Connect to the test stage** (one-time setup):
```bash
# Refresh your AWS credentials first, then:
./setup-test-env.sh
```
This fetches the API URL and API key from the `Deploy-test-MtgServer-test` CloudFormation stack and writes `.env.test`. Alternatively, copy `.env.test.example` to `.env.test` and fill in values manually.

**`.env.test` is gitignored** because it holds an API key. Never commit it.

### Running

```bash
# Desktop app against test stage (default)
npm run tauri:test

# Desktop app against local server
npm run tauri:local

# Browser-only against test stage
npm run dev

# Browser-only against local server
npm run dev:local

# Build desktop app
npm run tauri:build
```

### Environment Files

| File | Committed | Purpose |
|------|-----------|---------|
| `.env.localdev` | Yes | Local server URL (`http://localhost:13734`), used by `dev:local` and `tauri:local` |
| `.env.test` | No | Test stage API URL and API key (secret) |
| `.env.test.example` | Yes | Template for `.env.test` |

In dev mode the browser calls the server through the Vite proxy (`src/api/devProxy.ts`), so the server needs no CORS headers.

## API Surface

The server's API is in the root [PLANNING.md](../PLANNING.md#api-surface). The client (`src/api/client.ts`) calls every operation: `ping`, `createGame`, `joinGame`, `setReady`, `getGameState`, `submitAction`, `makeChoice`, `getLegalActions`, `listGames`, `leaveGame`, `getCardImage`, `getCard`, `listImplementedCards`, `getMatch`, `submitMatchDeck`, `choosePlayOrDraw`, `concedeMatch` and `offerRematch`. Reads time out after 15 seconds (`READ_TIMEOUT_MS`).

Every request for a seated player sends the `x-mtg-player-token` header. The token comes from CreateGame or JoinGame and lives in `localStorage` for 24 hours (`PLAYER_TOKEN_TTL_HOURS`, `src/api/playerTokens.ts`), so a player can close the browser and resume the seat from the lobby. A browser that refuses `localStorage` keeps tokens in memory. `offerRematch` also sends `x-mtg-lobby-token`, the token of the player's seat in the lobby they offer.

### How the client uses the server

- **Polling**: the game page polls `getGameState` and `getLegalActions` every 2 seconds (`GAME_POLL_INTERVAL_MS`, `src/stores/gameStore.ts`) and sends the `actionCount` it holds as `knownActionCount`. A `notModified` answer keeps the state it has. The lobby's game list and the match view poll every 3 seconds (`GAME_LIST_POLL_MS`, `MATCH_POLL_INTERVAL_MS`).
- **Targets**: the casting overlay offers the `legalTargets` of each target requirement (`src/components/game/CastingOverlay.tsx`). The target kinds are a fallback for a server that sends no list (`src/components/game/targetCandidates.ts`). When a requirement has a `relation`, such as Searing Blaze's "target creature that player controls", the overlay and the table offer only the targets the relation lists for the earlier target the player chose, and the overlay names the player who must control the target (`src/utils/targetLegality.ts`, `src/components/game/targetRelationHint.ts`).
- **Cast ways**: for a card with bestow, the overlay asks first whether to cast it as a creature or bestow it onto one of `bestowTarget.legalTargets`, then sends that choice as `castWay`, so the server does not ask again. Each other entry of `alternativeCosts` is a button in the payment step. A cost with a condition, such as spectacle, shows the condition under the heading (`src/components/game/alternativeCost.ts`).
- **Attackers**: the combat panel offers the creatures in the `attackers` list of the `DECLARE_ATTACKERS` action (`src/components/game/CombatPanel.tsx`).
- **Decisions**: `DecisionDialog` has a view for each kind: yes or no, choose objects, choose a number, choose modes, and order objects (trigger order) (`src/components/game/decision/`). The order of replacement and prevention effects (CR 616.1) is a choose-modes decision: the view shows the card of each effect and what the effect does, and marks the chosen effect "Applies first" (`src/components/game/decision/effectOrder.ts`).
- **Matches**: `MatchPanel` shows the score. Between games, `SideboardingScreen` swaps cards with the sideboard, submits the deck and lets the chooser pick play or draw, with a countdown to the sideboarding deadline (`src/components/match/`).
- **Rematch**: `RematchButton` opens a lobby and offers it with `offerRematch`, and both players end up in the lobby the server answers with (`src/components/lobby/rematch.ts`).
- **Spectators**: `SpectatePage` reads the game without a token, so it shows public information only.
- **Deck builder**: the card search lists the cards from `listImplementedCards`, 250 per page (`src/utils/registryCardNames.ts`), and the deck builder checks a deck against the Modern rules (`src/utils/deckValidation.ts`).
- **Presets**: `src/utils/presetDecks.ts` holds every deck in the deck table of [PLANNING.md](../PLANNING.md#target-decks). `src/utils/__tests__/presetDecksServerSync.test.ts` reads `server/src/cards/tests_decklists.rs` and fails when a preset differs.

### Key Types

- **GameFormat**: STANDARD, MODERN, LEGACY, VINTAGE, COMMANDER, PIONEER, PAUPER, DRAFT
- **GameStatus**: WAITING_FOR_PLAYERS, CHOOSING_PLAY_ORDER, MULLIGAN, IN_PROGRESS, FINISHED
- **ActionInput**: tagged union with 14 members (passPriority, playLand, castSpell, activateAbility, makeChoice, etc.)
- **PendingDecisionInfo**: the pending decision the player owes (yesNo, chooseObjects, chooseNumber, chooseMode, orderObjects)
- **SpellTarget**: tagged union (player or object)

## Tests

| Command | What it runs |
|---|---|
| `npm test` | Vitest: 172 test files, 1002 tests at commit `5c5ceb9`, including axe accessibility checks |
| `npm run lint` | ESLint |
| `npm run build` | `tsc --noEmit`, then the Vite build |
| `npm run e2e:typecheck` | `tsc` over the Playwright specs |
| `npm run e2e:local` | The Playwright specs against a seeded server in Docker (`e2e/run-local.sh`) |
| `npm run test:coverage` | Vitest with coverage. CI does not track coverage. |

`e2e/run-local.sh` starts a Postgres container on port 55433 and the server on port 13735, so it runs beside `./test-local.sh`. Each spec in `e2e/*.e2e.ts` names its game seed in a `const GAME_SEED = N;` line, and the script starts the server once per seed. The root [README.md](../README.md#browser-tests) lists the specs. CI runs the browser tests with `MTG_GAME_SEED=4`, so it runs the specs that name seed 4.

## Known Limitations

1. **Polling only**: no WebSocket.
2. **No mobile builds yet**: `tauri ios init` and `tauri android init` have not been run.
3. **Two seats**: the board lays out a near player and a far player (`src/components/game3d/boardSeats.ts`), and the server seats two.

## Future Improvements

- [ ] More themes: Art Deco, Synthwave/Neon, Parchment/Medieval, Mondrian
- [ ] WebSocket for real-time game state push
- [ ] Mobile builds (iOS/Android via Tauri v2)
- [ ] Sound effects for actions, combat, spells
- [ ] Card foil/holographic shader effects
- [ ] Particle systems per mana color
- [ ] Camera animations on spell resolution

## Current Status

The frontend offers every server deck as a preset and plays them against the local server in the browser, in single games and in best-of-three matches. It runs as a web app (`npm run dev`, `npm run dev:local`) and as a Tauri desktop app (`npm run tauri:test`, `npm run tauri:local`). CI runs `npm test`, `npm run lint` and `npm run build` in one job, and the browser tests in another.
