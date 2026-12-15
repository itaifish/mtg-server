/**
 * The game server sends no CORS headers, so a browser page served by the Vite
 * dev server cannot call it directly. Vite forwards this path to the server
 * instead. The Tauri app is not subject to CORS and keeps the direct URL.
 */
export const DEV_API_PROXY_PATH = '/api';

export interface BaseUrlInputs {
  envUrl: string;
  isDevServer: boolean;
  inTauri: boolean;
}

export function browserSafeBaseUrl({ envUrl, isDevServer, inTauri }: BaseUrlInputs): string {
  return isDevServer && !inTauri ? DEV_API_PROXY_PATH : envUrl;
}
