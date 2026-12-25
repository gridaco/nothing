import type { MessageBoxOptions } from 'electron';
import type { ShaderConsent } from '@nothing/host-kit/electron-main';
import { readFileSync, realpathSync, statSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { saveUserFile } from './user-file.ts';

/**
 * Whether the shaders of a project may run on this computer, by project folder.
 * The answers stay out of the projects, so that none can bring its own.
 */
export class ShaderConsents {
  private readonly file: string;

  constructor(userData: string) {
    this.file = join(userData, 'shader-consents.json');
  }

  /** Undefined if nobody was asked yet. */
  answer(project: string): boolean | undefined {
    const folder = projectFolder(project);
    return folder === undefined ? undefined : this.answers()[folder];
  }

  keep(project: string, allowed: boolean): void {
    const folder = projectFolder(project);
    if (folder !== undefined) saveUserFile(this.file, { ...this.answers(), [folder]: allowed });
  }

  private answers(): Record<string, boolean> {
    try {
      const saved: unknown = JSON.parse(readFileSync(this.file, 'utf8'));
      if (typeof saved !== 'object' || saved === null) return {};
      return Object.fromEntries(Object.entries(saved).filter(([, allowed]) => typeof allowed === 'boolean'));
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== 'ENOENT') console.warn('Could not read who may run shaders.', error);
      return {};
    }
  }
}

/** The folder of a project that is open as a folder, a timeline or a single scene. */
function projectFolder(project: string): string | undefined {
  try {
    const path = realpathSync(project);
    return statSync(path).isDirectory() ? path : dirname(path);
  } catch {
    // A project that was moved or removed has no answer.
  }
}

const mostFiles = 8;

/** Ask in plain sight for one open project, and keep the answer for its folder. */
export class ProjectShaderConsent implements ShaderConsent {
  private readonly project: string;
  private readonly consents: ShaderConsents;
  private readonly show: (question: MessageBoxOptions) => Promise<{ response: number }>;
  private files: readonly string[] = [];

  constructor(project: string, consents: ShaderConsents, show: ProjectShaderConsent['show']) {
    this.project = project;
    this.consents = consents;
    this.show = show;
  }

  get allowed(): boolean {
    return this.consents.answer(this.project) === true;
  }

  async ask(files: readonly string[]): Promise<boolean> {
    this.files = files;
    return this.consents.answer(this.project) ?? this.askAgain();
  }

  async askAgain(): Promise<boolean> {
    const folder = projectFolder(this.project) ?? this.project;
    const names = this.files.slice(0, mostFiles).map(file => fileName(folder, file));
    if (this.files.length > mostFiles) names.push(`and ${this.files.length - mostFiles} more`);
    const { response } = await this.show({
      type: 'question',
      message: 'Let this project run its shaders?',
      detail: [
        'A shader is a program that comes with a project and runs on your graphics card. ' +
          'Let it run only if you trust where this project comes from.',
        ...(names.length ? [names.join('\n')] : []),
        'You can change this later with File > Run This Project’s Shaders.',
      ].join('\n\n'),
      buttons: ['Run Shaders', 'Don’t Run'],
      defaultId: 1,
      cancelId: 1,
      noLink: true,
    });
    const allowed = response === 0;
    this.consents.keep(this.project, allowed);
    return allowed;
  }

  withdraw(): void {
    this.consents.keep(this.project, false);
  }
}

/** A name from the project, which must not be able to add lines of its own to the question. */
function fileName(folder: string, file: string): string {
  const inside = relative(folder, file);
  const name = (inside.startsWith('..') ? file : inside).replace(/[\p{C}\p{Zl}\p{Zp}]/gu, '\uFFFD');
  return name.length > 90 ? `…${name.slice(-89)}` : name;
}
