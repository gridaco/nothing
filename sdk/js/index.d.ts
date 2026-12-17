export interface NativeRuntime {
  /** Directory containing the worker, N4 CLI, media tools, and runtime metadata. */
  readonly directory: string;
  readonly executable: string;
  readonly version: string;
}

export function resolveRuntime(): NativeRuntime;
