export interface RecentProject {
  path: string;
  name: string;
}

export interface HomeBridge {
  recent(): Promise<RecentProject[]>;
  open(): Promise<void>;
  create(): Promise<void>;
  openRecent(path: string): Promise<void>;
}
