import type { RenderDiagnostic, RenderDiagnosticRange, RenderMetadata, RenderPolicy, RenderResult, ViewerBridge } from './types.ts';

function object(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function renderDiagnostics(value: unknown): RenderDiagnostic[] | undefined {
  if (value === undefined) return undefined;
  if (!Array.isArray(value) || !value.every(item => object(item) &&
    typeof item.code === 'string' && typeof item.phase === 'string' && typeof item.message === 'string' &&
    (item.source === undefined || object(item.source) && typeof item.source.file === 'string') &&
    (item.recovery === undefined || typeof item.recovery === 'string')))
    throw new Error('Invalid Nothing render diagnostics');
  return value;
}

export function renderDiagnosticRanges(value: unknown): RenderDiagnosticRange[] | undefined {
  if (value === undefined) return undefined;
  if (!Array.isArray(value)) throw new Error('Invalid Nothing render diagnostic ranges');
  return value.map(item => {
    if (!object(item) || !Array.isArray(item.ranges) || !item.ranges.every(range => Array.isArray(range) &&
      range.length === 2 && range.every(frame => Number.isSafeInteger(frame) && frame >= 0) && range[0] < range[1]))
      throw new Error('Invalid Nothing render diagnostic ranges');
    return { diagnostic: renderDiagnostics([item.diagnostic])![0], ranges: item.ranges };
  });
}

export function renderMetadata(value: unknown): RenderMetadata | undefined {
  if (value === undefined) return undefined;
  if (!object(value) || typeof value.fidelity !== 'string' ||
    (value.painter !== undefined && typeof value.painter !== 'string'))
    throw new Error('Invalid Nothing render metadata');
  return value as unknown as RenderMetadata;
}

export function renderResult(fields: Record<string, unknown>): RenderResult {
  const diagnostics = renderDiagnostics(fields.diagnostics);
  const render = renderMetadata(fields.render);
  return { ...(diagnostics && { diagnostics }), ...(render && { render }) };
}

export class RenderRequestError extends Error {
  readonly diagnostics: RenderDiagnostic[];

  constructor(message: string, diagnostics: RenderDiagnostic[]) {
    super(message);
    this.name = 'RenderRequestError';
    this.diagnostics = diagnostics;
  }
}

/** The shaders that may not run, if that is why there is no picture. */
export function refusedShaders(diagnostics: RenderDiagnostic[] = []): string[] {
  return diagnostics.flatMap(({ code, source }) => code === 'shader_refused' && source ? [source.file] : []);
}

export function renderRequestError(fields: Record<string, unknown>): Error {
  return requestError(String(fields.error), renderDiagnostics(fields.diagnostics));
}

/** An error that says why there is no picture, if that is what failed. */
export function requestError(message: string, diagnostics?: RenderDiagnostic[]): Error {
  return diagnostics?.length ? new RenderRequestError(message, diagnostics) : new Error(message);
}

export function confirmRenderPolicy(requested: RenderPolicy | undefined, actual: unknown) {
  if (requested === 'strict' && actual !== 'strict')
    throw new Error('Nothing host did not acknowledge strict rendering');
}

export type RenderFailureReply = {
  renderFailure: { message: string; diagnostics: RenderDiagnostic[] };
};

export async function renderFailureReply<T>(run: () => Promise<T>): Promise<T | RenderFailureReply> {
  try {
    return await run();
  } catch (error) {
    if (error instanceof RenderRequestError && error.diagnostics.length > 0) {
      return { renderFailure: { message: error.message, diagnostics: error.diagnostics } };
    }
    throw error;
  }
}

export function unwrapRenderFailure<T>(value: T | RenderFailureReply): T {
  if (object(value) && object(value.renderFailure) && typeof value.renderFailure.message === 'string') {
    throw new RenderRequestError(value.renderFailure.message, renderDiagnostics(value.renderFailure.diagnostics) ?? []);
  }
  return value as T;
}

/** Unwrap replies in the renderer world after Electron has cloned the data. */
export type ViewerWire = {
  [K in keyof ViewerBridge]: ViewerBridge[K] extends (...args: infer Args) => Promise<infer Result>
    ? (...args: Args) => Promise<Result | RenderFailureReply>
    : ViewerBridge[K];
};

export function connectViewer(bridge: ViewerWire): ViewerBridge {
  return Object.fromEntries(Object.entries(bridge).map(([name, operation]) => [name, (...args: unknown[]) => {
    const result: unknown = Reflect.apply(operation, bridge, args);
    return object(result) && typeof result.then === 'function' ? Promise.resolve(result).then(unwrapRenderFailure) : result;
  }])) as unknown as ViewerBridge;
}
