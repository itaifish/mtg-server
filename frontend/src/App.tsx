import { useState, useMemo } from 'react';
import { BrowserRouter, Routes, Route, Link } from 'react-router-dom';
import { ApiClientProvider } from './api/hooks';
import { ThemeProvider } from '@/theme';
import { APP_NAME } from './constants';
import { useUiStore } from './stores/uiStore';
import { LobbyPage } from './components/lobby';
import { GamePage } from './components/game';
import { SpectatePage, WATCH_ROUTE } from './components/spectate';
import { DeckBuilderPage } from './components/deckbuilder';
import { SettingsPanel } from './components/settings';
import { browserSafeBaseUrl } from './api/devProxy';
import { isTauri } from './services/storage';
import './styles/global.css';

const SETTINGS_KEY = 'mtg-settings';

const ENV_API_URL = import.meta.env.VITE_API_URL as string | undefined;
const ENV_API_KEY = import.meta.env.VITE_API_KEY as string | undefined;
const FALLBACK_URL = 'http://localhost:13734';

function getConfig(): { baseUrl: string; apiKey?: string } {
  // Env vars (from .env.local / .env.test) take priority.
  // localStorage only overrides if no env var is set.
  if (ENV_API_URL) {
    const baseUrl = browserSafeBaseUrl({ envUrl: ENV_API_URL, isDevServer: import.meta.env.DEV, inTauri: isTauri() });
    return { baseUrl, apiKey: ENV_API_KEY };
  }
  try {
    const raw = localStorage.getItem(SETTINGS_KEY);
    if (raw) {
      const s = JSON.parse(raw) as { serverUrl?: string; apiKey?: string };
      return {
        baseUrl: s.serverUrl || FALLBACK_URL,
        apiKey: s.apiKey || undefined,
      };
    }
  } catch { /* use defaults */ }
  return { baseUrl: FALLBACK_URL };
}

function Nav() {
  const toggleSettings = useUiStore((s) => s.toggleSettings);
  return (
    <nav aria-label="Main" className="app-nav" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: '8px 24px', background: 'var(--color-bg-secondary)', borderBottom: '1px solid var(--color-border)' }}>
      <div style={{ display: 'flex', gap: '16px', alignItems: 'center' }}>
        <Link to="/" style={{ fontWeight: 700, fontSize: '1.1rem', display: 'flex', alignItems: 'center', gap: '6px' }}><img src="/lasagna.svg" alt="" width="32" height="32" />{APP_NAME}</Link>
        <Link to="/deckbuilder" style={{ fontSize: '0.9rem', color: 'var(--color-text-muted)' }}>Deck Builder</Link>
      </div>
      <button onClick={toggleSettings} style={{ background: 'none', border: 'none', color: 'var(--color-text)', cursor: 'pointer', fontSize: '1.2rem', minWidth: '40px', minHeight: '40px' }} aria-label="Settings"><span aria-hidden="true">⚙</span></button>
    </nav>
  );
}

export function App() {
  const showSettings = useUiStore((s) => s.showSettings);
  const toggleSettings = useUiStore((s) => s.toggleSettings);
  const [configVersion, setConfigVersion] = useState(0);
  const config = useMemo(() => getConfig(), [configVersion]);

  const handleCloseSettings = () => {
    toggleSettings();
    setConfigVersion((v) => v + 1);
  };

  return (
    <ApiClientProvider config={config}>
      <BrowserRouter>
        <ThemeProvider>
          <Routes>
            <Route path="/" element={<><Nav /><LobbyPage /></>} />
            <Route path="/game/:gameId" element={<GamePage />} />
            <Route path={WATCH_ROUTE} element={<SpectatePage />} />
            <Route path="/deckbuilder" element={<><Nav /><DeckBuilderPage /></>} />
          </Routes>
          {showSettings && <SettingsPanel onClose={handleCloseSettings} />}
        </ThemeProvider>
      </BrowserRouter>
    </ApiClientProvider>
  );
}
