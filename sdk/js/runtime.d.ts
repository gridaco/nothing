/** The matching optional N4 installation selected by resolveRuntime(). */
export interface NativeRuntime {
  /** Directory containing the worker, N4 CLI, media tools, and runtime metadata. */
  readonly directory: string;
  /** Absolute path of n4-host for the editor binding. The separate n4 CLI lives beside it. */
  readonly executable: string;
  /** Exact installed version of the native package for this platform. */
  readonly version: string;
}

/**
 * Locate the optional native host for the current machine without launching it.
 * Throws for unsupported platforms, missing files or a mismatched package.
 * Scene authoring works without a native installation.
 */
export function resolveRuntime(): NativeRuntime;
