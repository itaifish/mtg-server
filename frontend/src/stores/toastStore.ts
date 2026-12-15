import { create } from 'zustand';

export interface Toast {
  id: number;
  message: string;
}

export interface ToastState {
  toasts: Toast[];
}

export interface ToastActions {
  /** A message that is already on screen is not shown a second time. */
  showError: (message: string) => void;
  dismiss: (id: number) => void;
  clear: () => void;
}

let nextToastId = 1;

export const useToastStore = create<ToastState & ToastActions>()((set, get) => ({
  toasts: [],

  showError: (message) => {
    if (get().toasts.some((toast) => toast.message === message)) return;
    set((state) => ({ toasts: [...state.toasts, { id: nextToastId++, message }] }));
  },

  dismiss: (id) => set((state) => ({ toasts: state.toasts.filter((toast) => toast.id !== id) })),

  clear: () => set({ toasts: [] }),
}));
