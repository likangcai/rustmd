import type { Router } from './router';
import type { AppConfig, AppView, DocumentTab, RecentFile } from './types';

export interface AppHost {
  config: AppConfig;
  router: Router;
  tabs: DocumentTab[];
  activeTabId: string | null;
  readonly activeTab: DocumentTab | null;
  openPath(path: string): Promise<void>;
  newTab(): void;
  closeTab(id: string): Promise<void>;
  saveTab(tab: DocumentTab, saveAs?: boolean): Promise<boolean>;
  updateConfig(patch: Partial<AppConfig>): Promise<void>;
  refreshRecent(): Promise<void>;
  showSettings(section?: string): void;
  navigate(view: AppView): void;
  getRecentFiles(): Promise<RecentFile[]>;
  onTabChanged(): void;
}
