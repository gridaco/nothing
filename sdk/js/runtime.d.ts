/** The matching optional Nothing installation selected by resolveRuntime(). */
export interface NativeRuntime {
  /** Directory containing the worker, native CLI, media tools, and runtime metadata. */
  readonly directory: string;
  /** Absolute worker path for the editor binding. The CLI lives beside it as nothing (n4 on older releases). */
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
