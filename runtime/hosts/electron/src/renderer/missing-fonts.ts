import type { FontReport, ViewerDocument } from '@nothing/host-kit/types';

export function mountMissingFonts(toolbar: HTMLElement, dialog: HTMLDialogElement) {
  const button = toolbar.querySelector<HTMLButtonElement>('[data-role=missing-fonts]')!;
  const label = button.querySelector('span')!;
  const list = dialog.querySelector('ul')!;
  const close = dialog.querySelector<HTMLButtonElement>('[data-role=missing-font-close]')!;
  let sessionId: string | undefined;
  let families: FontReport['missingFamilies'] = [];

  function renderDetails() {
    const items = document.createDocumentFragment();
    for (const { family, uses } of families) {
      const item = document.createElement('li');
      const heading = document.createElement('h3');
      heading.textContent = family;
      const locations = document.createElement('ul');
      for (const { file, line, column, element, weight, substitute } of uses) {
        const location = document.createElement('li');
        const source = document.createElement('div');
        source.textContent = `${file}:${line}:${column} · <${element}>${weight === null ? '' : ` · Weight ${weight}`}`;
        location.append(source);
        if (substitute) {
          const fallback = document.createElement('div');
          fallback.textContent = `Substitute: ${substitute}`;
          location.append(fallback);
        }
        locations.append(location);
      }
      item.append(heading, locations);
      items.append(item);
    }
    list.replaceChildren(items);
  }

  button.onclick = () => {
    renderDetails();
    dialog.showModal();
  };
  close.onclick = () => dialog.close();
  dialog.addEventListener('close', () => {
    if (!dialog.open) list.replaceChildren();
  });
  dialog.addEventListener('keydown', event => event.stopPropagation());

  return (doc: ViewerDocument) => {
    families = doc.snapshot.fontReport.missingFamilies;
    const available = families.length > 0;
    const moveFocus = !available &&
      (document.activeElement === button || dialog.contains(document.activeElement));
    button.hidden = !available;
    label.textContent = families.length === 1 ? '1 missing font' : `${families.length} missing fonts`;
    if (dialog.open) {
      if (!available || sessionId !== doc.sessionId) dialog.close();
      else renderDetails();
    }
    sessionId = doc.sessionId;
    if (moveFocus) toolbar.focus();
  };
}
