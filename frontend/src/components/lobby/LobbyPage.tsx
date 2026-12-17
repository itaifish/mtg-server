import { useState, useEffect, useMemo } from 'react';
import { useSearchParams } from 'react-router-dom';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useApiClient } from '@/api/hooks';
import { GameStatus } from '@/types/enums';
import { gameStatusLabel } from '@/utils/gameStatusLabels';
import { APP_NAME } from '@/constants';
import { ErrorBanner, Input, Select, Button } from '@/components/shared';
import { CreateGameForm } from './CreateGameForm';
import { GameList } from './GameList';
import { JoinGameDialog } from './JoinGameDialog';
import { WaitingRoom } from './WaitingRoom';
import { ResumeGames } from './ResumeGames';
import { JOIN_QUERY_PARAM } from './inviteLink';
import {
  ALL_FORMATS,
  FORMAT_FILTER_OPTIONS,
  SORT_OPTIONS,
  isFormatFilter,
  isGameSort,
  viewGames,
  type FormatFilter,
  type GameSort,
} from './gameListView';
import { GAME_LIST_POLL_MS, useGameList } from './useGameList';

const PAGE_SIZE = 10;
const DEFAULT_SORT: GameSort = 'newest';

const statusOptions = [
  { value: '', label: 'All Statuses' },
  ...Object.values(GameStatus).map((s) => ({ value: s, label: gameStatusLabel(s) })),
];

const mutedStyle: React.CSSProperties = { color: 'var(--color-text-muted)' };

export function LobbyPage() {
  const { gameId, games, error, clearError } = useLobbyStore();
  const client = useApiClient();
  const [searchParams, setSearchParams] = useSearchParams();
  const [chosenGameId, setChosenGameId] = useState<string | null>(null);
  const [search, setSearch] = useState('');
  const [status, setStatus] = useState('');
  const [format, setFormat] = useState<FormatFilter>(ALL_FORMATS);
  const [sort, setSort] = useState<GameSort>(DEFAULT_SORT);
  const [offset, setOffset] = useState(0);

  const invitedGameId = searchParams.get(JOIN_QUERY_PARAM);
  const joiningGameId = chosenGameId ?? invitedGameId;

  useEffect(() => { setOffset(0); }, [search, status]);

  const params = useMemo(() => ({
    ...(search && { search }),
    ...(status && { status: status as GameStatus }),
    limit: PAGE_SIZE,
    offset,
  }), [search, status, offset]);

  const { load, retry } = useGameList(client, params);

  useEffect(() => {
    if (gameId && invitedGameId) setSearchParams({}, { replace: true });
  }, [gameId, invitedGameId, setSearchParams]);

  if (gameId) return <WaitingRoom />;

  const shownGames = viewGames(games, { format, sort });
  const filtersActive = search !== '' || status !== '' || format !== ALL_FORMATS;
  const hasMore = games.length >= PAGE_SIZE;
  const joiningGameName = games.find((g) => g.gameId === joiningGameId)?.name;

  const openJoin = (id: string) => {
    clearError();
    setChosenGameId(id);
  };

  const closeJoin = () => {
    setChosenGameId(null);
    clearError();
    if (invitedGameId) setSearchParams({}, { replace: true });
  };

  const clearFilters = () => {
    setSearch('');
    setStatus('');
    setFormat(ALL_FORMATS);
  };

  const listBody = () => {
    if (load.kind === 'loading' && games.length === 0) {
      return <p role="status" style={mutedStyle}>Loading games...</p>;
    }
    return <GameList games={shownGames} onJoin={openJoin} filtersActive={filtersActive} onClearFilters={clearFilters} />;
  };

  return (
    <main className="page-container" style={{ maxWidth: '800px', margin: '0 auto', padding: '24px', display: 'flex', flexDirection: 'column', gap: '24px' }}>
      <h1>{APP_NAME} Lobby</h1>
      {error && !joiningGameId && <ErrorBanner message={error} onDismiss={clearError} />}
      <ResumeGames />
      <div className="lobby-columns" style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: '24px' }}>
        <CreateGameForm />
        <div style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
          <h2 className="heading-sm">Available Games</h2>
          <div className="lobby-filters" style={{ display: 'flex', gap: '8px', flexWrap: 'wrap' }}>
            <div style={{ flex: '1 1 140px' }}>
              <Input aria-label="Search games" placeholder="Search games..." value={search} onChange={(e) => setSearch(e.target.value)} />
            </div>
            <div style={{ flex: '0 1 180px' }}>
              <Select aria-label="Game status" options={statusOptions} value={status} onChange={(e) => setStatus(e.target.value)} />
            </div>
            <div style={{ flex: '0 1 140px' }}>
              <Select aria-label="Game format" options={FORMAT_FILTER_OPTIONS} value={format}
                onChange={(e) => { if (isFormatFilter(e.target.value)) setFormat(e.target.value); }} />
            </div>
            <div style={{ flex: '0 1 160px' }}>
              <Select aria-label="Sort games" options={SORT_OPTIONS} value={sort}
                onChange={(e) => { if (isGameSort(e.target.value)) setSort(e.target.value); }} />
            </div>
          </div>
          {load.kind === 'failed' && (
            <div role="alert" style={{ display: 'flex', gap: '8px', alignItems: 'center', flexWrap: 'wrap', color: 'var(--color-danger-text, var(--color-danger))' }}>
              <span>{`Could not load the game list: ${load.message}. Trying again every ${GAME_LIST_POLL_MS / 1000} seconds.`}</span>
              <Button variant="secondary" onClick={retry}>Retry now</Button>
            </div>
          )}
          {listBody()}
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
            <Button variant="secondary" disabled={offset === 0} onClick={() => setOffset((o) => Math.max(0, o - PAGE_SIZE))}>
              <span aria-hidden="true">← </span>Prev
            </Button>
            <span style={{ ...mutedStyle, fontSize: '0.85rem' }}>
              Page {Math.floor(offset / PAGE_SIZE) + 1}
            </span>
            <Button variant="secondary" disabled={!hasMore} onClick={() => setOffset((o) => o + PAGE_SIZE)}>
              Next<span aria-hidden="true"> →</span>
            </Button>
          </div>
        </div>
      </div>
      {joiningGameId && <JoinGameDialog gameId={joiningGameId} gameName={joiningGameName} onClose={closeJoin} />}
    </main>
  );
}
