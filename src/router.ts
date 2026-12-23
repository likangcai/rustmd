import type { AppView } from './types';

type Listener = (view: AppView) => void;

export class Router {
  private listeners: Listener[] = [];
  current: AppView = 'home';

  onChange(fn: Listener) {
    this.listeners.push(fn);
  }

  navigate(view: AppView) {
    if (this.current === view) return;
    this.current = view;
    for (const fn of this.listeners) fn(view);
  }
}
