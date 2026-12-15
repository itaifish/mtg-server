import { describe, expect, it } from 'vitest';
import { DEV_API_PROXY_PATH, browserSafeBaseUrl } from './devProxy';

const SERVER_URL = 'http://localhost:13734';

describe('browserSafeBaseUrl', () => {
  it('routes a browser on the dev server through the proxy', () => {
    expect(browserSafeBaseUrl({ envUrl: SERVER_URL, isDevServer: true, inTauri: false })).toBe(DEV_API_PROXY_PATH);
  });

  it('keeps the direct URL inside Tauri', () => {
    expect(browserSafeBaseUrl({ envUrl: SERVER_URL, isDevServer: true, inTauri: true })).toBe(SERVER_URL);
  });

  it('keeps the direct URL in a production build', () => {
    expect(browserSafeBaseUrl({ envUrl: SERVER_URL, isDevServer: false, inTauri: false })).toBe(SERVER_URL);
  });
});
