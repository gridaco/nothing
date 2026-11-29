// The values of the selected layer, one field for each. A field is drawn for
// the type of its property: a number, a pair, a colour, a text or a choice.
// The pane knows no kind of layer and no file format, so a property the
// engine adds to its table shows here without a change.
import type { LayerProperties, LayerProperty, LayerRef, PropertyValue } from '../client/types.ts';
import {
  labelOf, layoutKey, rgbOf, scrubbed, settable, shownNumber, typedNumber, withAxis, withRgb,
} from './property-fields.ts';

/** A run of changes to one value that leaves one step of history: a number dragged, a colour picked through. */
export interface PropertyRun {
  to(value: PropertyValue): void;
  end(): Promise<void>;
}

/** What the pane needs of a viewer. `mountViewer` returns one as `properties`. */
export interface PropertySource {
  /** What each selected layer has. Nothing where an edit overtook the question: a change follows. */
  list(): Promise<LayerProperties[] | undefined>;
  /** The selection or a value may have changed. */
  onChange(listener: () => void): () => void;
  set(layer: LayerRef, property: string, value: PropertyValue): Promise<void>;
  run(layer: LayerRef, property: string): PropertyRun;
}

/** Pointer travel that turns a press on a number into a drag. */
const dragThreshold = 3;

interface Field {
  row: HTMLElement;
  /** Show what the list says now. A field that is being edited keeps what it shows. */
  show(property: LayerProperty): void;
}

export function mountPropertiesPane(mount: HTMLElement, source: PropertySource, onError: (error: unknown) => void) {
  const abort = new AbortController();
  const { signal } = abort;
  mount.classList.add('n4-properties');
  mount.replaceChildren();
  const header = document.createElement('div');
  header.className = 'n4-properties-header';
  const title = document.createElement('span');
  title.className = 'n4-properties-title';
  const kind = document.createElement('span');
  kind.className = 'n4-properties-kind';
  header.append(title, kind);
  const body = document.createElement('div');
  body.className = 'n4-properties-list';
  mount.append(header, body);

  let key: string | undefined;
  let fields = new Map<string, Field>();
  let generation = 0;
  /** Puts back the number a drag began with. Set while a number is dragged. */
  let cancelDrag: (() => void) | undefined;

  function failed(error: unknown) {
    onError(error);
    // The field shows what was asked for. Show what the layer has.
    void refresh();
  }

  function row(property: LayerProperty) {
    const element = document.createElement('div');
    element.className = 'n4-property';
    element.dataset.property = property.name;
    element.dataset.state = property.state;
    const name = document.createElement('span');
    name.className = 'n4-property-name';
    name.textContent = labelOf(property.name);
    const field = document.createElement('span');
    field.className = 'n4-property-field';
    element.append(name, field);
    return { element, field };
  }

  /** One box of a field: what it holds is drawn inside it, with its letter or its unit. */
  function box() {
    const element = document.createElement('span');
    element.className = 'n4-property-box';
    return element;
  }

  /** A number that is typed, or dragged sideways to change it as the pointer moves. */
  function numberInput(
    layer: LayerRef, property: LayerProperty, label: string,
    make: (value: number) => PropertyValue,
  ) {
    const input = document.createElement('input');
    input.type = 'text';
    input.inputMode = 'decimal';
    input.spellcheck = false;
    input.autocomplete = 'off';
    input.className = 'n4-property-number';
    input.setAttribute('aria-label', label);
    let value = 0;
    let drag: { id: number; x: number; start: number; run?: PropertyRun } | undefined;
    const editing = () => document.activeElement === input || drag !== undefined;
    const commit = (next: number) => {
      if (next === value) return;
      void source.set(layer, property.name, make(next)).catch(failed);
    };
    function endDrag(cancelled: boolean) {
      const held = drag;
      if (!held) return;
      drag = undefined;
      cancelDrag = undefined;
      delete mount.dataset.scrubbing;
      if (input.hasPointerCapture(held.id)) input.releasePointerCapture(held.id);
      if (!held.run) {
        // A press that did not travel is a click, which types.
        if (!cancelled) {
          input.focus();
          input.select();
        }
        return;
      }
      if (cancelled) {
        // Back at the value it began with, the run leaves nothing to undo.
        input.value = shownNumber(held.start);
        held.run.to(make(held.start));
      }
      void held.run.end().catch(failed);
    }
    input.addEventListener('pointerdown', event => {
      // A focused field is being typed in, and the pointer places its caret.
      if (event.button !== 0 || document.activeElement === input || drag) return;
      event.preventDefault();
      input.setPointerCapture(event.pointerId);
      drag = { id: event.pointerId, x: event.clientX, start: value };
      cancelDrag = () => endDrag(true);
    }, { signal });
    input.addEventListener('pointermove', event => {
      if (drag?.id !== event.pointerId) return;
      const travel = event.clientX - drag.x;
      if (!drag.run) {
        if (Math.abs(travel) < dragThreshold) return;
        drag.run = source.run(layer, property.name);
        mount.dataset.scrubbing = '';
      }
      const next = scrubbed(drag.start, travel, property, { coarse: event.shiftKey, fine: event.altKey });
      // The number follows the pointer at once. The picture follows the engine.
      input.value = shownNumber(next);
      drag.run.to(make(next));
    }, { signal });
    input.addEventListener('pointerup', event => {
      if (drag?.id === event.pointerId) endDrag(false);
    }, { signal });
    const lost = (event: PointerEvent) => {
      if (drag?.id === event.pointerId) endDrag(true);
    };
    input.addEventListener('pointercancel', lost, { signal });
    input.addEventListener('lostpointercapture', lost, { signal });
    input.addEventListener('keydown', event => {
      if (event.key === 'Enter') {
        event.preventDefault();
        input.blur();
      } else if (event.key === 'Escape') {
        event.preventDefault();
        input.value = shownNumber(value);
        input.blur();
      } else if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
        event.preventDefault();
        const from = typedNumber(input.value) ?? value;
        const next = scrubbed(from, event.key === 'ArrowUp' ? 1 : -1, property, { coarse: event.shiftKey, fine: event.altKey });
        input.value = shownNumber(next);
        commit(next);
      }
    }, { signal });
    input.addEventListener('blur', () => {
      const typed = typedNumber(input.value);
      input.value = shownNumber(typed ?? value);
      if (typed !== undefined) commit(typed);
    }, { signal });
    return {
      input,
      show(next: number) {
        value = next;
        if (!editing()) input.value = shownNumber(next);
      },
    };
  }

  function numberField(layer: LayerRef, property: LayerProperty): Field {
    const { element, field } = row(property);
    const number = numberInput(layer, property, labelOf(property.name), value => value);
    const cell = box();
    cell.append(number.input);
    if (property.unit) cell.append(unit(property.unit));
    field.append(cell);
    return {
      row: element,
      show(next) {
        element.dataset.state = next.state;
        if (typeof next.value === 'number') number.show(next.value);
      },
    };
  }

  function unit(text: string) {
    const element = document.createElement('span');
    element.className = 'n4-property-unit';
    element.textContent = text === 'deg' ? '°' : text;
    return element;
  }

  function pairField(layer: LayerRef, property: LayerProperty): Field {
    const { element, field } = row(property);
    let pair: [number, number] = [0, 0];
    const axes = ([0, 1] as const).map(axis => {
      const letter = axis === 0 ? 'X' : 'Y';
      const number = numberInput(layer, property, labelOf(property.name) + ' ' + letter, value => withAxis(pair, axis, value));
      const tag = document.createElement('span');
      tag.className = 'n4-property-axis';
      tag.textContent = letter;
      const cell = box();
      cell.append(tag, number.input);
      field.append(cell);
      return number;
    });
    return {
      row: element,
      show(next) {
        element.dataset.state = next.state;
        if (!Array.isArray(next.value)) return;
        pair = [next.value[0], next.value[1]];
        axes.forEach((number, axis) => number.show(pair[axis]));
      },
    };
  }

  function colourField(layer: LayerRef, property: LayerProperty): Field {
    const { element, field } = row(property);
    const well = document.createElement('input');
    well.type = 'color';
    well.className = 'n4-property-well';
    well.setAttribute('aria-label', labelOf(property.name));
    const text = document.createElement('input');
    text.type = 'text';
    text.spellcheck = false;
    text.autocomplete = 'off';
    text.className = 'n4-property-text n4-property-hex';
    text.setAttribute('aria-label', labelOf(property.name) + ' as hexadecimal');
    const cell = box();
    cell.classList.add('n4-property-wide');
    cell.append(well, text);
    field.append(cell);
    let value = '#000000';
    let run: PropertyRun | undefined;
    // Every colour the well passes through is shown. The whole pick is one step.
    well.addEventListener('input', () => {
      run ??= source.run(layer, property.name);
      const next = withRgb(value, well.value);
      text.value = next;
      run.to(next);
    }, { signal });
    well.addEventListener('change', () => {
      const picked = run;
      run = undefined;
      if (picked) void picked.end().catch(failed);
      else void source.set(layer, property.name, withRgb(value, well.value)).catch(failed);
    }, { signal });
    text.addEventListener('keydown', event => {
      if (event.key === 'Enter') {
        event.preventDefault();
        text.blur();
      } else if (event.key === 'Escape') {
        event.preventDefault();
        text.value = value;
        text.blur();
      }
    }, { signal });
    text.addEventListener('blur', () => {
      const typed = text.value.trim();
      if (typed === '' || typed === value) text.value = value;
      else void source.set(layer, property.name, typed).catch(failed);
    }, { signal });
    return {
      row: element,
      show(next) {
        element.dataset.state = next.state;
        if (typeof next.value !== 'string') return;
        value = next.value;
        if (!run) well.value = rgbOf(value);
        if (document.activeElement !== text && !run) text.value = value;
      },
    };
  }

  function textField(layer: LayerRef, property: LayerProperty): Field {
    const { element, field } = row(property);
    const input = property.lines ? document.createElement('textarea') : document.createElement('input');
    if (input instanceof HTMLInputElement) input.type = 'text';
    else input.rows = 3;
    input.spellcheck = false;
    input.className = 'n4-property-text';
    input.setAttribute('aria-label', labelOf(property.name));
    field.append(input);
    let value = '';
    (input as HTMLElement).addEventListener('keydown', event => {
      // Return ends a line of a text that has lines. With Command or Control it is done.
      const done = event.key === 'Enter' && (!property.lines || event.metaKey || event.ctrlKey);
      if (done) {
        event.preventDefault();
        input.blur();
      } else if (event.key === 'Escape') {
        event.preventDefault();
        input.value = value;
        input.blur();
      }
    }, { signal });
    input.addEventListener('blur', () => {
      if (input.value !== value) void source.set(layer, property.name, input.value).catch(failed);
    }, { signal });
    return {
      row: element,
      show(next) {
        element.dataset.state = next.state;
        if (typeof next.value !== 'string') return;
        value = next.value;
        if (document.activeElement !== input) input.value = value;
      },
    };
  }

  function choiceField(layer: LayerRef, property: LayerProperty): Field {
    const { element, field } = row(property);
    const select = document.createElement('select');
    select.className = 'n4-property-choice';
    select.setAttribute('aria-label', labelOf(property.name));
    for (const choice of property.choices ?? []) {
      const option = document.createElement('option');
      option.value = choice;
      option.textContent = labelOf(choice);
      select.append(option);
    }
    field.append(select);
    let value = '';
    select.addEventListener('change', () => {
      const next = select.value;
      // Leave the keyboard with the film, so Space still plays.
      select.blur();
      if (next !== value) void source.set(layer, property.name, next).catch(failed);
    }, { signal });
    return {
      row: element,
      show(next) {
        element.dataset.state = next.state;
        if (typeof next.value !== 'string') return;
        value = next.value;
        select.value = value;
      },
    };
  }

  /** A value that changes over time, or one that cannot be read: said, and not set. */
  function noteField(property: LayerProperty): Field {
    const { element, field } = row(property);
    const note = document.createElement('span');
    note.className = 'n4-property-note';
    note.textContent = property.state === 'keyed' ? 'Keyed' : property.reason ?? 'Cannot be set here';
    if (property.state === 'keyed') note.title = 'This value has keys, which cannot be edited here yet.';
    field.append(note);
    return { row: element, show() {} };
  }

  function build(layer: LayerRef, property: LayerProperty): Field {
    if (!settable(property)) return noteField(property);
    switch (property.type) {
      case 'number': return numberField(layer, property);
      case 'pair': return pairField(layer, property);
      case 'colour': return colourField(layer, property);
      case 'choice': return choiceField(layer, property);
      default: return textField(layer, property);
    }
  }

  /** The rows under a heading for each group, in the order the engine lists them. */
  function sections(properties: LayerProperty[]) {
    const made: HTMLElement[] = [];
    let section: HTMLElement | undefined;
    for (const property of properties) {
      const field = fields.get(property.name);
      if (!field) continue;
      if (section?.dataset.group !== property.group) {
        section = document.createElement('section');
        section.className = 'n4-properties-section';
        section.dataset.group = property.group;
        const heading = document.createElement('h3');
        heading.className = 'n4-properties-heading';
        heading.textContent = labelOf(property.group);
        section.append(heading);
        made.push(section);
      }
      section.append(field.row);
    }
    return made;
  }

  function message(text: string) {
    const element = document.createElement('p');
    element.className = 'n4-properties-empty';
    element.textContent = text;
    body.replaceChildren(element);
    fields = new Map();
    title.textContent = 'Inspector';
    kind.textContent = '';
  }

  function render(listed: LayerProperties[]) {
    const next = layoutKey(listed);
    const [only] = listed;
    if (next !== key) {
      key = next;
      mount.dataset.layers = String(listed.length);
      if (!only) message('Select a layer to see its values.');
      // TODO(editor): Show the values several layers share, and set them on each.
      else if (listed.length > 1) message(listed.length + ' layers are selected. Select one to change its values.');
      else {
        fields = new Map(only.properties.map(property => [property.name, build(only.layer, property)]));
        body.replaceChildren(...sections(only.properties));
      }
    }
    if (listed.length !== 1) return;
    const named = only.properties.find(property => property.name === 'name')?.value;
    title.textContent = typeof named === 'string' && named ? named : labelOf(only.kind);
    kind.textContent = labelOf(only.kind);
    for (const property of only.properties) fields.get(property.name)?.show(property);
  }

  async function refresh() {
    const mine = ++generation;
    try {
      const listed = await source.list();
      if (listed && mine === generation && !signal.aborted) render(listed);
    } catch (error) {
      if (!signal.aborted) onError(error);
    }
  }

  // Escape puts a dragged number back, before anything else hears the key.
  window.addEventListener('keydown', event => {
    if (event.key !== 'Escape' || !cancelDrag) return;
    event.preventDefault();
    event.stopPropagation();
    cancelDrag();
  }, { capture: true, signal });
  const unsubscribe = source.onChange(() => { void refresh(); });
  void refresh();
  return {
    refresh,
    dispose() {
      abort.abort();
      unsubscribe();
      mount.replaceChildren();
    },
  };
}
