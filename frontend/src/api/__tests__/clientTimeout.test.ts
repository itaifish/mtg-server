import { afterEach, describe, expect, it, vi } from 'vitest';
import { MtgApiClient, READ_TIMEOUT_MS } from '../client';

const BASE_URL = 'http://localhost:13734';
const GAME_ID = 'g1';

/** A server that never answers. The request only ends when its signal aborts it. */
function silentServer() {
  return vi.spyOn(globalThis, 'fetch').mockImplementation(
    (_url, init) => new Promise((_resolve, reject) => {
      init?.signal?.addEventListener('abort', () => reject(init.signal?.reason));
    }),
  );
}

describe('MtgApiClient request timeout', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.useRealTimers();
  });

  it('gives up on a read the server never answers', async () => {
    vi.useFakeTimers();
    silentServer();
    const client = new MtgApiClient({ baseUrl: BASE_URL });

    const read = client.getGameState({ gameId: GAME_ID });
    const outcome = read.then(() => 'answered', () => 'gave up');
    await vi.advanceTimersByTimeAsync(READ_TIMEOUT_MS);

    expect(await outcome).toBe('gave up');
  });

  it('never aborts an action, which the server may already have applied', async () => {
    const spy = silentServer();
    const client = new MtgApiClient({ baseUrl: BASE_URL });

    void client.createGame({ format: 'MODERN', gameName: 'g', playerName: 'Alice', decklist: [] });
    await vi.waitFor(() => expect(spy).toHaveBeenCalledOnce());

    expect(spy.mock.calls[0][1]?.method).toBe('POST');
    expect(spy.mock.calls[0][1]?.signal).toBeUndefined();
  });
});
