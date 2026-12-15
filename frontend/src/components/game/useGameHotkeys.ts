import { useEffect } from 'react';
import { useUiStore } from '@/stores/uiStore';

interface GameHotkeysOptions {
  canPassPriority: boolean;
  hasPriority: boolean;
  onPassPriority: () => void;
}

function isInteractive(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  return ['INPUT', 'TEXTAREA', 'SELECT', 'BUTTON', 'A'].includes(target.tagName);
}

/** Space passes priority. Escape backs out of targeting and casting. */
export function useGameHotkeys({ canPassPriority, hasPriority, onPassPriority }: GameHotkeysOptions) {
  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        const ui = useUiStore.getState();
        if (ui.targetingMode) ui.exitTargetingMode();
        if (ui.pendingCast) ui.cancelCasting();
        if (ui.selectedObjectId != null) ui.deselectObject();
        return;
      }

      if (isInteractive(event.target)) return;
      if (event.code !== 'Space' || event.repeat) return;
      if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
      if (!canPassPriority || !hasPriority) return;

      const ui = useUiStore.getState();
      if (ui.targetingMode || ui.pendingCast) return;
      if (document.querySelector('[role="dialog"]')) return;

      event.preventDefault();
      onPassPriority();
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [canPassPriority, hasPriority, onPassPriority]);
}