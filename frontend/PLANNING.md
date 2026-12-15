# MTG Frontend: Planning

## Overview

Magic: The Gathering game client. Ships as a desktop/mobile app via Tauri v2, with web browser fallback. Connects to the mtg-server Rust backend via REST API.

### Stack

| Library | Version | Purpose |
|---------|---------|---------|
| React | 19 | UI framework |
| TypeScript | 5.7 (strict) | Type safety, zero `any` |
| Vite | 6 | Build tool, HMR |
| Tauri | 2 | Desktop/mobile shell, native file I/O |
| react-three-fiber | 9 | 3D card rendering and battlefield |
| @react-three/drei | 10 | R3F helpers (Text, OrbitControls) |
| @react-spring/three | 10 | Physics-based animations |
| zustand | 5 | Lightweight state management |
| react-router-dom | 7 | Client-side routing |
| vitest | 3 | Testing framework |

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
│   │   ├── enums.ts        # GameFormat, GameStatus, ManaType, LegalActionType
│   │   ├── models.ts       # PlayerInfo, DecklistEntry, LegalAction, etc.
│   │   ├── actions.ts      # ActionInput union, SpellTarget, MakeChoice answers
│   │   ├── api.ts          # Request and response types for every operation
│   │   └── game3d.ts       # Card and zone data for the 3D board
│   ├── api/
│   │   ├── client.ts       # MtgApiClient: typed fetch wrapper, one method per operation
│   │   ├── playerTokens.ts # Player tokens in sessionStorage
│   │   ├── devProxy.ts     # Vite dev proxy path, so the browser avoids CORS
│   │   └── hooks.tsx       # ApiClientProvider context, useApiClient hook
│   ├── theme/              # Theme engine and the three themes
│   ├── services/           # StorageService (Tauri or web), card image cache
│   ├── stores/             # zustand: gameStore (polling), lobbyStore, uiStore, toastStore
│   ├── hooks/              # useGameActions, useCardImage
│   ├── utils/              # Preset decks, registry card names, mana payment, turn hints
│   ├── components/
│   │   ├── shared/         # Button, Input, Select, Modal, ErrorBanner, LoadingSpinner
│   │   ├── lobby/          # LobbyPage, CreateGameForm, DeckPicker, GameList, WaitingRoom
│   │   ├── game/           # GamePage, ActionBar, casting, combat, mana, stack, log,
│   │   │   │               # mulligan, game over, turn guide, hotkeys
│   │   │   └── decision/   # DecisionDialog and one view per decision kind
│   │   ├── game3d/         # R3F board, Card3D, zones, animations, camera
│   │   ├── deckbuilder/    # DeckBuilderPage (Tauri file I/O or localStorage)
│   │   └── settings/       # SettingsPanel
│   └── styles/global.css
├── src-tauri/              # Tauri v2 backend (Rust)
│   ├── tauri.conf.json     # App config (1280x800, devUrl, frontendDist)
│   ├── capabilities/       # Permissions: fs:appdata read/write, dialog, opener
│   └── src/lib.rs          # 6 Tauri commands and the mobile entry point
└── package.json
```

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
npm ci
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
npm run tauri build
```

### Environment Files

| File | Committed | Purpose |
|------|-----------|---------|
| `.env.localdev` | Yes | Local server URL (`http://localhost:13734`), used by `dev:local` and `tauri:local` |
| `.env.test` | No | Test stage API URL and API key (secret) |
| `.env.test.example` | Yes | Template for `.env.test` |

In dev mode the browser calls the server through the Vite proxy (`src/api/devProxy.ts`), so the server needs no CORS headers.

## API Surface

The server's API is summarized in the root [PLANNING.md](../PLANNING.md#api-surface). The client (`src/api/client.ts`) calls every operation: Ping, CreateGame, JoinGame, LeaveGame, ListGames, SetReady, GetGameState, SubmitAction (with `makeChoice` for decisions), GetLegalActions and GetCardImage.

Every request for a seated player sends the `x-mtg-player-token` header. The token comes from CreateGame or JoinGame and lives in `sessionStorage`, so a reload keeps the seat and closing the tab ends it.

### Key Types

- **GameFormat**: STANDARD, MODERN, LEGACY, VINTAGE, COMMANDER, PIONEER, PAUPER, DRAFT
- **GameStatus**: WAITING_FOR_PLAYERS, CHOOSING_PLAY_ORDER, MULLIGAN, IN_PROGRESS, FINISHED
- **ActionInput**: tagged union with 14 members (passPriority, playLand, castSpell, activateAbility, makeChoice, etc.)
- **PendingDecisionInfo**: the pending decision the player owes (yesNo, chooseObjects, chooseNumber, chooseMode, orderObjects)
- **SpellTarget**: tagged union (player or object)

## Phase Plan

| # | Phase | Status |
|---|-------|--------|
| 0 | API surface exploration | Done |
| 1 | Project scaffold (Vite, React, TS, R3F, zustand) | Done |
| 2 | Core types and API client layer | Done |
| 3 | State management (zustand stores) | Done |
| 4 | 2D UI screens (lobby, game HUD, deck builder, settings) | Done |
| 5 | 3D game board (R3F canvas, cards, zones, camera) | Done |
| 6 | Game interaction (actions, priority, combat) | Done |
| 7 | Animations and polish (react-spring, particles) | Done |
| 8 | Testing | Done |
| 9 | Refactor and polish | Done |
| 10 | .gitignore and Tauri v2 integration | Done |
| 11 | Theme system (Classic Dark, Cubist, Shattered Glass) | Done |
| 12 | Player tokens that survive a reload | Done |
| 13 | Decision dialog for every decision kind | Done |
| 14 | Casting choices: X, modes, alternative costs, Phyrexian life, restricted mana | Done |
| 15 | Game log, stack view, graveyard viewer, mulligan and game over screens | Done |
| 16 | Deck presets for Boros Energy and Eldrazi Tron | Done |
| 17 | Playtest of Boros vs Tron in a real browser | Done |

## Statistics

| Metric | Value |
|---|---|
| Source files (non-test `.ts`/`.tsx`) | 124 |
| Test files | 88 |
| Total tests | 555 |
| TSC errors | 0 |
| ESLint errors | 0 |
| Themes | 3 |

Coverage is not tracked in CI. Run `npm run test:coverage` to measure it.

## Known Limitations

1. **Polling only**: no WebSocket. The game page polls every 2 seconds and the lobby every 3 seconds.
2. **No spectator view**: the server has no spectator support yet.
3. **No mobile builds yet**: `tauri ios init` and `tauri android init` have not been run.
4. **Static card name list**: `src/utils/registryCardNames.ts` copies the server registry. A test reads the Rust card list in `server/src/cards/tests_completeness.rs` to keep them in sync.

## Future Improvements

- [ ] More themes: Art Deco, Synthwave/Neon, Parchment/Medieval, Mondrian
- [ ] WebSocket for real-time game state push
- [ ] Mobile builds (iOS/Android via Tauri v2)
- [ ] Sound effects for actions, combat, spells
- [ ] Spectator mode
- [ ] Card foil/holographic shader effects
- [ ] Particle systems per mana color
- [ ] Camera animations on spell resolution

## Current Status

The frontend plays a full Boros Energy vs Eldrazi Tron game against the local server in the browser. It runs as a web app (`npm run dev`, `npm run dev:local`) and as a Tauri desktop app (`npm run tauri:test`, `npm run tauri:local`). CI runs `npm test`, `tsc`, `npm run lint` and `npm run build` on every push.
