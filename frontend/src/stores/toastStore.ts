import { create } from 'zustand';

export const ToastKind = {
  ERROR: 'error',
  /** Something the player should know that is not a failure. */
  NOTICE: 'notice',
} as const;
export type ToastKind = (typeof ToastKind)[keyof typeof ToastKind];

export interface Toast {
  id: number;
  message: string;
  kind: ToastKind;
}

export interface ToastState {
  toasts: Toast[];
}

export interface ToastActions {
  /** A message that is already on screen is not shown a second time. */
  showError: (message: string) => void;
  /** A message that is already on screen is not shown a second time. */
  showNotice: (message: string) => void;
  dismiss: (id: number) => void;
  clear: () => void;
}

let nextToastId = 1;

export const useToastStore = create<ToastState & ToastActions>()((set, get) => {
  const show = (message: string, kind: ToastKind) => {
    if (get().toasts.some((toast) => toast.message === message)) return;
    set((state) => ({ toasts: [...state.toasts, { id: nextToastId++, message, kind }] }));
  };

  return {
    toasts: [],

    showError: (message) => show(message, ToastKind.ERROR),
    showNotice: (message) => show(message, ToastKind.NOTICE),

    dismiss: (id) => set((state) => ({ toasts: state.toasts.filter((toast) => toast.id !== id) })),

    clear: () => set({ toasts: [] }),
  };
});
