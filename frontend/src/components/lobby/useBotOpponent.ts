import { useEffect, useState } from 'react';
import type { MtgApiClient } from '@/api/client';
import { BOT_OPPONENT_TEXT, type BotOpponentStatus } from './botOpponent';

/** Asks the server once whether it can seat the trained bot. A failed request leaves the option off. */
export function useBotOpponent(client: MtgApiClient): BotOpponentStatus {
  const [status, setStatus] = useState<BotOpponentStatus>({ kind: 'checking' });

  useEffect(() => {
    let current = true;
    const ask = async () => {
      let next: BotOpponentStatus;
      try {
        const res = await client.getBotOpponent();
        next = res.available
          ? { kind: 'available', trainedDeckIds: res.trainedDeckIds }
          : { kind: 'unavailable', reason: res.unavailableReason ?? BOT_OPPONENT_TEXT.noReason };
      } catch {
        next = { kind: 'unavailable', reason: BOT_OPPONENT_TEXT.unreachable };
      }
      if (current) setStatus(next);
    };
    void ask();
    return () => {
      current = false;
    };
  }, [client]);

  return status;
}
