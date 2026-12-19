/// <reference types="vitest" />
import { defineConfig, loadEnv, searchForWorkspaceRoot } from 'vite';
import react from '@vitejs/plugin-react';
import { resolve } from 'path';
import { DEV_API_PROXY_PATH } from './src/api/devProxy';

const host = process.env.TAURI_DEV_HOST;
const RUST_SOURCES = [resolve(__dirname, '../server/src'), resolve(__dirname, '../engine/src')];

export default defineConfig(({ mode }) => {
  const apiUrl = loadEnv(mode, process.cwd(), 'VITE_').VITE_API_URL;
  const proxy = apiUrl
    ? {
        [DEV_API_PROXY_PATH]: {
          target: apiUrl,
          changeOrigin: true,
          rewrite: (path: string) => path.slice(DEV_API_PROXY_PATH.length),
        },
      }
    : undefined;
  return {
  plugins: [react()],
  resolve: {
    alias: {
      '@': resolve(__dirname, 'src'),
    },
  },
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    host: host || false,
    // Vite serves only files under the frontend package unless a path is listed here.
    // The sync tests in src/utils/__tests__ import Rust sources with `?raw`, and without
    // this entry Vite refuses them with "Denied ID .../tests_completeness.rs?raw".
    fs: {
      allow: [searchForWorkspaceRoot(process.cwd()), ...RUST_SOURCES],
    },
    hmr: host
      ? {
          protocol: 'ws',
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      ignored: ['**/src-tauri/**'],
    },
    proxy,
  },
  envPrefix: ['VITE_', 'TAURI_ENV_*'],
  build: {
    target:
      process.env.TAURI_ENV_PLATFORM === 'windows'
        ? 'chrome105'
        : 'safari13',
    minify: !process.env.TAURI_ENV_DEBUG ? 'esbuild' : false,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
  test: {
    globals: true,
    environment: 'jsdom',
    setupFiles: ['./src/test/setup.ts'],
    coverage: {
      provider: 'v8',
      thresholds: {
        branches: 90,
        functions: 90,
        lines: 90,
        statements: 90,
      },
    },
  },
};
});
