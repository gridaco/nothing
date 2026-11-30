import { createIcons, FolderOpen, Plus } from 'lucide';
import type { HomeBridge, RecentProject } from './types.ts';

declare global { interface Window { n4Home: HomeBridge } }

const bridge = window.n4Home;
const create = document.querySelector<HTMLButtonElement>('[data-role=home-create]')!;
const open = document.querySelector<HTMLButtonElement>('[data-role=home-open]')!;
const recent = document.querySelector<HTMLUListElement>('[data-role=home-recent]')!;
const empty = document.querySelector<HTMLElement>('[data-role=home-empty]')!;
const error = document.querySelector<HTMLElement>('[data-role=home-error]')!;
let busy = false;

function setError(message: string) {
  error.textContent = message;
  error.hidden = !message;
}

function errorMessage(cause: unknown) {
  const message = cause instanceof Error ? cause.message : String(cause);
  return message.replace(/^Error invoking remote method '[^']+': (?:Error: )?/, '');
}

function setBusy(value: boolean) {
  busy = value;
  create.disabled = open.disabled = value;
  for (const button of recent.querySelectorAll('button')) button.disabled = value;
}

async function perform(action: () => Promise<void>) {
  if (busy) return;
  const focused = document.activeElement;
  setBusy(true);
  setError('');
  try {
    await action();
  } catch (cause) {
    setError(errorMessage(cause));
  } finally {
    setBusy(false);
    if (focused instanceof HTMLElement && document.activeElement === document.body) focused.focus();
  }
}

function projectRow(project: RecentProject) {
  const item = document.createElement('li');
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'home-project';
  button.dataset.role = 'home-recent-project';
  button.dataset.path = project.path;
  button.title = project.path;
  button.disabled = busy;

  const thumbnail = document.createElement('span');
  thumbnail.className = 'home-thumbnail';
  thumbnail.setAttribute('aria-hidden', 'true');
  const label = document.createElement('span');
  const name = document.createElement('span');
  name.className = 'home-project-name';
  name.textContent = project.name;
  const path = document.createElement('span');
  path.className = 'home-project-path';
  path.textContent = project.path;
  label.append(name, path);
  button.append(thumbnail, label);
  item.append(button);
  button.onclick = () => void perform(() => bridge.openRecent(project.path));
  return item;
}

async function loadRecentProjects() {
  try {
    const projects = await bridge.recent();
    empty.hidden = projects.length > 0;
    recent.hidden = projects.length === 0;
    recent.replaceChildren(...projects.map(projectRow));
    empty.textContent = 'No recent projects';
  } catch (cause) {
    empty.hidden = true;
    setError(errorMessage(cause));
  }
}

createIcons({ icons: { FolderOpen, Plus }, attrs: { 'aria-hidden': 'true' } });
create.onclick = () => void perform(bridge.create);
open.onclick = () => void perform(bridge.open);
void loadRecentProjects();
