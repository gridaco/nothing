/** Where a person changes whether the shaders of the open project run. */
export const shaderMenu = 'File > Run This Project’s Shaders';

/** A name from a project, which must not be able to add lines of its own to a message. */
export function plainName(name: string): string {
  const plain = name.replace(/[\p{C}\p{Zl}\p{Zp}]/gu, '\uFFFD');
  return plain.length > 90 ? `…${plain.slice(-89)}` : plain;
}

/**
 * What a person reads in place of a picture whose shaders may not run. `step` leads
 * to the menu from wherever they read it.
 */
export function shaderRefusal(files: readonly string[], step = 'choose'): string {
  const [first, ...more] = files.map(file => plainName(file.split(/[\\/]/).at(-1)!));
  const names = more.length ? `${first} and ${more.length} more` : first;
  return `${names} may not run. If you trust this project, ${step} ${shaderMenu}.`;
}
