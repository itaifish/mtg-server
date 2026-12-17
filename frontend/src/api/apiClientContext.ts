import { createContext } from 'react';
import type { MtgApiClient } from './client';

export const ApiClientContext = createContext<MtgApiClient | null>(null);