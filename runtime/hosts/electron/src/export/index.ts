import { formatElapsedTime } from '@nothing/host-kit/timeline';
import type { ExportStatus } from '@nothing/host-kit/types';
import { createIcons, Download, Film } from 'lucide';
import { createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { Progress } from '../renderer/ui/progress.tsx';
import type { ExportDialogBridge, ExportProject } from './types.ts';

declare global { interface Window { nothingExport: ExportDialogBridge } }

const bridge = window.nothingExport;
const projectName = document.querySelector<HTMLElement>('#export-project')!;
const size = document.querySelector<HTMLElement>('[data-field=size]')!;
const fps = document.querySelector<HTMLElement>('[data-field=fps]')!;
const duration = document.querySelector<HTMLElement>('[data-field=duration]')!;
const status = document.querySelector<HTMLElement>('[role=status]')!;
const meter = document.querySelector<HTMLElement>('#export-meter')!;
const progress = createRoot(document.querySelector<HTMLElement>('#export-progress')!);
const percent = document.querySelector<HTMLElement>('[data-role=export-percent]')!;
const start = document.querySelector<HTMLButtonElement>('[data-role=start-export]')!;
const strict = document.querySelector<HTMLInputElement>('[data-role=strict-rendering]')!;
const cancel = document.querySelector<HTMLButtonElement>('[data-role=cancel-export]')!;
const addToMedia = document.querySelector<HTMLButtonElement>('[data-role=add-export-to-media]')!;
const close = document.querySelector<HTMLButtonElement>('[data-role=close-export]')!;

let active = true;
let closing = false;
let cancelling = false;

function report(text: string, level = 'info', detail = text) {
  if (status.textContent !== text) status.textContent = text;
  status.dataset.level = level;
  status.title = detail;
}

function reportError(error: unknown) {
  report(error instanceof Error ? error.message : String(error), 'error');
}

function showProject(project: ExportProject) {
  projectName.textContent = project.name;
  projectName.title = project.name;
  size.textContent = project.size.join(' × ');
  fps.textContent = new Intl.NumberFormat(undefined, { maximumFractionDigits: 3 })
    .format(project.fps[0] / project.fps[1]) + ' fps';
  duration.textContent = formatElapsedTime(project.duration, project.fps);
}

function showMeter(value: number) {
  progress.render(createElement(Progress, {
    value,
    'aria-label': 'Export progress',
  }));
  percent.textContent = Math.floor(value) + '%';
  meter.hidden = false;
}

function showProgress(job: Extract<ExportStatus, { rendered: number }>) {
  const percent = job.frames > 0 ? job.rendered / job.frames * 100 : 0;
  showMeter(Math.max(0, Math.min(100, percent)));
  cancel.hidden = false;
  close.hidden = true;
  cancel.disabled = cancelling || job.state === 'cancelling';
  if (!cancel.disabled && (document.activeElement === document.body || document.activeElement === start)) {
    cancel.focus({ preventScroll: true });
  }
  if (cancel.disabled) report('Cancelling export…');
  else report(job.rendered < job.frames ? 'Exporting MP4…' : 'Saving MP4…');
}

async function exportVideo() {
  start.disabled = strict.disabled = meter.hidden = addToMedia.hidden = true;
  let completed = false;
  report('');
  try {
    const project = await bridge.inspect();
    showProject(project);
    let job = await bridge.startExport(project.revision, strict.checked ? 'strict' : 'bestEffort');
    if (!job) return;
    while (active && (job.state === 'running' || job.state === 'cancelling')) {
      showProgress(job);
      await new Promise(resolve => setTimeout(resolve, 200));
      if (!active) return;
      job = await bridge.exportStatus();
    }
    if (!active) return;
    switch (job.state) {
      case 'completed':
        completed = true;
        addToMedia.hidden = !project.canAddToMedia;
        showMeter(100);
        const messages = job.report.diagnostics?.map(({ diagnostic }) => diagnostic.message) ?? [];
        const summary = messages.length ? ' · ' + [...new Set(messages)].join(' · ') : '';
        report('Exported ' + job.path.split(/[\\/]/).at(-1) + summary, 'success', job.path);
        break;
      case 'cancelled': report('Export cancelled'); break;
      case 'failed': reportError(job.error); break;
      case 'idle': reportError('The export job ended before saving a video.'); break;
    }
  } catch (error) {
    if (active) reportError(error);
  } finally {
    meter.hidden = !completed;
    cancel.hidden = true;
    cancelling = cancel.disabled = close.hidden = start.disabled = strict.disabled = false;
    if (document.activeElement === document.body || document.activeElement === cancel) {
      (addToMedia.hidden ? start : addToMedia).focus({ preventScroll: true });
    }
  }
}

async function cancelVideo() {
  cancel.disabled = cancelling = true;
  report('Cancelling export…');
  try {
    await bridge.cancelExport();
  } catch (error) {
    if (active) reportError(error);
    cancel.disabled = cancelling = false;
  }
}

async function closeDialog() {
  if (closing) return;
  closing = true;
  try {
    await bridge.requestClose();
  } catch (error) {
    if (active) reportError(error);
  } finally {
    closing = false;
  }
}

async function reuseExport() {
  addToMedia.disabled = start.disabled = true;
  try {
    await bridge.addToMedia();
    addToMedia.hidden = true;
    await closeDialog();
  } catch (error) {
    if (active) reportError(error);
  } finally {
    addToMedia.disabled = start.disabled = false;
  }
}

async function mount() {
  createIcons({ icons: { Download, Film }, attrs: { 'aria-hidden': 'true' } });
  close.onclick = closeDialog;
  addToMedia.onclick = reuseExport;
  document.addEventListener('keydown', event => {
    if (event.key === 'Escape') void closeDialog();
  });
  window.addEventListener('pagehide', () => {
    active = false;
    progress.unmount();
  }, { once: true });
  const project = await bridge.inspect();
  showProject(project);
  start.onclick = () => void exportVideo();
  cancel.onclick = cancelVideo;
  start.disabled = false;
  start.focus();
}
void mount().catch(reportError);
