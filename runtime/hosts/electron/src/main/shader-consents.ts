import type { MessageBoxOptions } from 'electron';
import type { ShaderConsent } from '@nothing/host-kit/electron-main';
import { existsSync, readFileSync, realpathSync, statSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { plainName, shaderMenu } from '../lib/shader-words.ts';
import { saveUserFile } from './user-file.ts';

/**
 * Whether the shaders of a project may run on this computer, by the path of the
 * project. The answers stay out of the projects, so that none can bring its own.
 */
export class ShaderConsents {
  private readonly file: string;

  constructor(userData: string) {
    this.file = join(userData, 'shader-consents.json');
  }

  /** Undefined if nobody was asked yet. */
  answer(project: string): boolean | undefined {
    const path = ownPath(project);
    return path === undefined ? undefined : this.answers()[path];
  }

  keep(project: string, allowed: boolean): void {
    const path = ownPath(project);
    if (path !== undefined) saveUserFile(this.file, { ...this.answers(), [path]: allowed });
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

/**
 * What a person trusts with a project: a film's folder with all that is in it, or
 * a scene without a film. That one says nothing about the scenes beside it, which
 * can come from anybody.
 */
function ownPath(project: string): string | undefined {
  try {
    const path = realpathSync(project);
    if (statSync(path).isDirectory()) return path;
    for (let folder = dirname(path); ; folder = dirname(folder)) {
      if (existsSync(join(folder, 'composition.timeline'))) return folder;
      if (folder === dirname(folder)) return path;
    }
  } catch {
    // A project that was moved or removed has no answer.
  }
}

const mostFiles = 8;

/** Ask in plain sight for one open project, and keep the answer. */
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
    const names = this.files.slice(0, mostFiles).map(file => this.nameOf(file));
    if (this.files.length > mostFiles) names.push(`and ${this.files.length - mostFiles} more`);
    const { response } = await this.show({
      type: 'question',
      message: 'Let this project run its shaders?',
      detail: [
        'A shader is a program that comes with a project and runs on your graphics card. ' +
          'Let it run only if you trust where this project comes from.',
        ...(names.length ? [names.join('\n')] : []),
        `You can change this later with ${shaderMenu}.`,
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

  private nameOf(file: string): string {
    const path = ownPath(this.project) ?? this.project;
    const isFolder = statSync(path, { throwIfNoEntry: false })?.isDirectory();
    const inside = relative(isFolder ? path : dirname(path), file);
    return plainName(inside.startsWith('..') ? file : inside);
  }
}
