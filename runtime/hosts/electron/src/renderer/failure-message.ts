import { refusedShaders, RenderRequestError } from '@nothing/host-kit/viewer';
import { shaderRefusal } from '../lib/shader-words.ts';

/** What a person reads about a failure. For a shader that may not run, that is how to let it. */
export function failureMessage(error: unknown): string {
  if (!(error instanceof Error)) return String(error);
  // A reload that failed says more around the reason.
  const reason = error.cause instanceof Error ? error.cause : error;
  const refused = reason instanceof RenderRequestError ? refusedShaders(reason.diagnostics) : [];
  return refused.length ? error.message.replace(reason.message, () => shaderRefusal(refused)) : error.message;
}
