// The values of the selected layer, one field for each. A field is drawn for
// the type of its property: a number, a pair, a colour, a text or a choice.
// The pane knows no kind of layer and no file format, so a property the
// engine adds to its table shows here without a change.
import { sameEditorTarget, type EditorTarget, type KeyEasing, type LayerProperty, type LayerRef, type PointControls, type PointTool, type PropertyList, type PropertyValue, type TransformPropertyValues } from '../client/types.ts';
import {
  easingName, keyAt, labelOf, layoutKey, outgoingKey, rgbOf, scrubbed, settable, shownNumber, typedNumber, withAxis, withRgb,
} from './property-fields.ts';

/** A run of changes to one value that leaves one step of history: a number dragged, a colour picked through. */
export interface PropertyRun {
  to(value: PropertyValue): void;
  end(): Promise<void>;
}

/** Values from the active viewport edit or its exact release. */
export interface PropertyPreview {
  frame: number;
  values: TransformPropertyValues[];
  held: boolean;
}

export interface PropertyPointControls {
  selection: EditorTarget | null;
  controls?: PointControls;
  tool?: PointTool;
  busy: boolean;
}

/** What the pane needs of a viewer. `mountViewer` returns one as `properties`. */
export interface PropertySource {
  /** Omit properties the engine says the canvas can edit when that surface is available. */
  canvasTextEditing?: boolean;
  /**
   * What each selected layer has, with each value as it is at the playhead.
   * Nothing where an edit overtook the question: a change follows.
   */
  list(): Promise<PropertyList | undefined>;
  /** The selection, a value or the playhead under a keyed value may have changed. */
  onChange(listener: () => void): () => void;
  /** Follow a viewport edit without asking for another accepted list. */
  onPreview?(listener: (preview: PropertyPreview | undefined) => void): () => void;
  onPointControls?(listener: (controls: PropertyPointControls) => void): () => void;
  setPointTool?(tool?: PointTool): Promise<void>;
  centerPivot?(): Promise<void>;
  setGeometryAnchor?(anchor: [number, number]): Promise<void>;
  /** Give a property a value. A keyed one takes it as a key at the playhead. */
  set(layer: LayerRef, property: string, value: PropertyValue): Promise<void>;
  run(layer: LayerRef, property: string): PropertyRun;
  /** Switch the keys of a property on, with one key at the playhead, or off. */
  setKeyed(layer: LayerRef, property: string, keyed: boolean): Promise<void>;
  /** Take away the key at `frame` of the film. */
  removeKey(layer: LayerRef, property: string, frame: number): Promise<void>;
  /** Choose how a value leaves the key at `frame` of the film. */
  setEasing(layer: LayerRef, property: string, frame: number, easing: KeyEasing): Promise<void>;
}

/** The frame the list was read at and the easings it names, for the key controls of a row. */
type Shown = Pick<PropertyList, 'frame' | 'easings'>;

/** Pointer travel that turns a press on a number into a drag. */
const dragThreshold = 3;

const resizeOrigins: { label: string; anchor: [number, number] }[] = [
  { label: 'Top left', anchor: [0, 0] },
  { label: 'Top', anchor: [0.5, 0] },
  { label: 'Top right', anchor: [1, 0] },
  { label: 'Left', anchor: [0, 0.5] },
  { label: 'Center', anchor: [0.5, 0.5] },
  { label: 'Right', anchor: [1, 0.5] },
  { label: 'Bottom left', anchor: [0, 1] },
  { label: 'Bottom', anchor: [0.5, 1] },
  { label: 'Bottom right', anchor: [1, 1] },
];

function originValue(label: string) {
  return label.toLowerCase().replaceAll(' ', '-');
}

interface Field {
  row: HTMLElement;
  /** Show what the list says now. A field that is being edited keeps what it shows. */
  show(property: LayerProperty, shown: Shown): void;
}

export function mountPropertiesPane(mount: HTMLElement, source: PropertySource, onError: (error: unknown) => void) {
  const abort = new AbortController();
  const { signal } = abort;
  mount.classList.add('nothing-properties');
  mount.replaceChildren();
  const header = document.createElement('div');
  header.className = 'nothing-properties-header';
  const title = document.createElement('span');
  title.className = 'nothing-properties-title';
  const kind = document.createElement('span');
  kind.className = 'nothing-properties-kind';
  header.append(title, kind);
  const body = document.createElement('fieldset');
  body.className = 'nothing-properties-list';
  mount.append(header, body);

  let key: string | undefined;
  let fields = new Map<string, Field>();
  let generation = 0;
  let accepted: PropertyList | undefined;
  let preview: PropertyPreview | undefined;
  let shownValues: Record<string, PropertyValue> | undefined;
  let pointState: PropertyPointControls | undefined;
  /** Puts back the number a drag began with. Set while a number is dragged. */
  let cancelDrag: (() => void) | undefined;

  function failed(error: unknown) {
    onError(error);
    // The field shows what was asked for. Show what the layer has.
    void refresh();
  }

  const centerPivot = document.createElement('button');
  centerPivot.type = 'button';
  centerPivot.className = 'nothing-property-point-control';
  centerPivot.dataset.role = 'center-pivot';
  centerPivot.textContent = 'Center pivot';
  centerPivot.hidden = true;
  centerPivot.addEventListener('click', () => {
    void source.centerPivot?.().catch(failed);
  }, { signal });

  const resizeFrom = document.createElement('details');
  resizeFrom.className = 'nothing-property-point-control nothing-property-resize-from';
  resizeFrom.hidden = true;
  const resizeSummary = document.createElement('summary');
  resizeSummary.textContent = 'Resize from';
  resizeSummary.dataset.role = 'resize-from-toggle';
  resizeSummary.addEventListener('click', event => {
    event.preventDefault();
    if (resizeSummary.getAttribute('aria-disabled') === 'true') return;
    void source.setPointTool?.(resizeFrom.open ? undefined : 'geometryAnchor').catch(failed);
  }, { signal });
  resizeSummary.addEventListener('keydown', event => {
    if (event.key !== 'Escape' || !resizeFrom.open) return;
    event.stopPropagation();
    void source.setPointTool?.().catch(failed);
  }, { signal });
  const resizePreset = document.createElement('select');
  resizePreset.dataset.role = 'resize-from';
  resizePreset.setAttribute('aria-label', 'Resize from');
  resizePreset.title = 'Where a typed width, height, or radius edit grows from';
  for (const label of [...resizeOrigins.map(origin => origin.label), 'Custom']) {
    const option = document.createElement('option');
    option.textContent = label;
    option.value = originValue(label);
    option.disabled = label === 'Custom';
    resizePreset.append(option);
  }
  resizePreset.addEventListener('change', () => {
    const selected = resizeOrigins.find(origin => originValue(origin.label) === resizePreset.value);
    if (selected) void source.setGeometryAnchor?.(selected.anchor).catch(failed).finally(showPointControls);
  }, { signal });
  resizeFrom.append(resizeSummary, resizePreset);

  function showPointControls() {
    const [layer] = accepted?.layers ?? [];
    const controls = layer && accepted?.layers.length === 1 &&
      sameEditorTarget(pointState?.selection, { kind: 'layer', ...layer.layer }) ? pointState?.controls : undefined;
    const { pivot, geometryAnchor } = controls ?? {};
    const canResize = geometryAnchor?.editable === true && !pointState?.busy;
    centerPivot.hidden = !pivot || !source.centerPivot;
    centerPivot.disabled = !pivot?.editable || !!pointState?.busy;
    centerPivot.title = pivot?.reason ?? 'Move the pivot to the current center and hold the artwork in place';
    resizeFrom.hidden = !geometryAnchor || !source.setPointTool || !source.setGeometryAnchor;
    resizeFrom.open = !resizeFrom.hidden && pointState?.tool === 'geometryAnchor';
    resizeSummary.setAttribute('aria-disabled', String(!canResize));
    resizeSummary.title = geometryAnchor?.reason ?? 'Choose how the shape grows when typing dimensions';
    resizePreset.disabled = !canResize;
    const current = resizeOrigins.find(({ anchor }) => anchor.every((value, axis) => value === geometryAnchor?.anchor[axis]));
    resizePreset.value = current ? originValue(current.label) : 'custom';
  }

  function row(layer: LayerRef, property: LayerProperty) {
    const element = document.createElement('div');
    element.className = 'nothing-property';
    element.dataset.property = property.name;
    element.dataset.state = property.state;
    const name = document.createElement('span');
    name.className = 'nothing-property-name';
    const label = document.createElement('span');
    label.className = 'nothing-property-label';
    label.textContent = labelOf(property.name);
    name.append(label);
    const field = document.createElement('span');
    field.className = 'nothing-property-field';
    element.append(name, field);
    const keys = property.keyable ? keyControls(layer, property.name, name, field) : undefined;
    /** What every kind of field shows of a row: its state and its keys. */
    const show = (next: LayerProperty, shown: Shown) => {
      element.dataset.state = next.state;
      keys?.show(next, shown);
    };
    return { element, field, show };
  }

  /**
   * The key button of a value that can be keyed, beside its name, and the
   * easing of the stretch the playhead is in, under its field. The button
   * adds a key at the playhead and takes away the one that stands there, as
   * the keyframe button of Final Cut Pro, Premiere and Resolve does.
   */
  function keyControls(layer: LayerRef, property: string, name: HTMLElement, field: HTMLElement) {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'nothing-property-key';
    button.dataset.role = 'key';
    const easing = document.createElement('select');
    easing.className = 'nothing-property-easing';
    easing.dataset.role = 'easing';
    easing.setAttribute('aria-label', 'Easing of ' + labelOf(property));
    easing.title = 'How the value changes in the segment at the playhead';
    easing.hidden = true;
    name.append(button);
    let now: LayerProperty | undefined;
    let frame = 0;
    let listed = '';
    button.addEventListener('click', event => {
      if (!now) return;
      const keyed = now.state === 'keyed';
      // Option takes every key away and leaves the value the playhead shows.
      const done = event.altKey && keyed ? source.setKeyed(layer, property, false)
        : keyed && keyAt(now, frame) ? source.removeKey(layer, property, frame)
        : keyed && now.value !== undefined ? source.set(layer, property, now.value)
        : source.setKeyed(layer, property, true);
      button.blur();
      void done.catch(failed);
    }, { signal });
    easing.addEventListener('change', () => {
      const from = now && outgoingKey(now);
      const next = easing.value;
      // Leave the keyboard with the film, so Space still plays.
      easing.blur();
      if (from && next !== easingName(from.easing)) void source.setEasing(layer, property, from.frame, next).catch(failed);
    }, { signal });
    return {
      show(next: LayerProperty, shown: Shown) {
        now = next;
        frame = shown.frame;
        const keyed = next.state === 'keyed';
        const on = keyed && keyAt(next, frame) !== undefined;
        button.dataset.key = on ? 'on' : keyed ? 'off' : 'none';
        button.setAttribute('aria-pressed', String(on));
        button.disabled = next.state === 'held';
        const what = labelOf(property).toLowerCase();
        const label = on ? 'Remove the key of ' + what + ' at the playhead'
          : 'Add a key of ' + what + ' at the playhead';
        button.setAttribute('aria-label', label);
        button.title = keyed ? label + '. Option-click removes every key.' : label;
        const from = keyed ? outgoingKey(next) : undefined;
        easing.hidden = !from;
        if (!from) return;
        if (!easing.isConnected) field.append(easing);
        const current = easingName(from.easing);
        const names = current === 'custom' ? [...shown.easings, current] : shown.easings;
        if (names.join(' ') !== listed) {
          listed = names.join(' ');
          easing.replaceChildren(...names.map(value => {
            const option = document.createElement('option');
            option.value = value;
            option.textContent = labelOf(value);
            // A curve of one's own is kept and shown. It is not one to choose.
            option.disabled = value === 'custom';
            return option;
          }));
        }
        if (document.activeElement !== easing) easing.value = current;
      },
    };
  }

  /** One box of a field: what it holds is drawn inside it, with its letter or its unit. */
  function box() {
    const element = document.createElement('span');
    element.className = 'nothing-property-box';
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
    input.className = 'nothing-property-number';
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
    const { element, field, show } = row(layer, property);
    const number = numberInput(layer, property, labelOf(property.name), value => value);
    const cell = box();
    cell.append(number.input);
    if (property.unit) cell.append(unit(property.unit));
    field.append(cell);
    return {
      row: element,
      show(next, shown) {
        show(next, shown);
        if (typeof next.value === 'number') number.show(next.value);
      },
    };
  }

  function unit(text: string) {
    const element = document.createElement('span');
    element.className = 'nothing-property-unit';
    element.textContent = text === 'deg' ? '°' : text;
    return element;
  }

  function pairField(layer: LayerRef, property: LayerProperty): Field {
    const { element, field, show } = row(layer, property);
    let pair: [number, number] = [0, 0];
    const axes = ([0, 1] as const).map(axis => {
      const letter = axis === 0 ? 'X' : 'Y';
      const number = numberInput(layer, property, labelOf(property.name) + ' ' + letter, value => withAxis(pair, axis, value));
      const tag = document.createElement('span');
      tag.className = 'nothing-property-axis';
      tag.textContent = letter;
      const cell = box();
      cell.append(tag, number.input);
      field.append(cell);
      return number;
    });
    return {
      row: element,
      show(next, shown) {
        show(next, shown);
        if (!Array.isArray(next.value)) return;
        pair = [next.value[0], next.value[1]];
        axes.forEach((number, axis) => number.show(pair[axis]));
      },
    };
  }

  function colourField(layer: LayerRef, property: LayerProperty): Field {
    const { element, field, show } = row(layer, property);
    const well = document.createElement('input');
    well.type = 'color';
    well.className = 'nothing-property-well';
    well.setAttribute('aria-label', labelOf(property.name));
    const text = document.createElement('input');
    text.type = 'text';
    text.spellcheck = false;
    text.autocomplete = 'off';
    text.className = 'nothing-property-text nothing-property-hex';
    text.setAttribute('aria-label', labelOf(property.name) + ' as hexadecimal');
    const cell = box();
    cell.classList.add('nothing-property-wide');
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
      show(next, shown) {
        show(next, shown);
        if (typeof next.value !== 'string') return;
        value = next.value;
        if (!run) well.value = rgbOf(value);
        if (document.activeElement !== text && !run) text.value = value;
      },
    };
  }

  function textField(layer: LayerRef, property: LayerProperty): Field {
    const { element, field, show } = row(layer, property);
    const input = property.lines ? document.createElement('textarea') : document.createElement('input');
    if (input instanceof HTMLInputElement) input.type = 'text';
    else input.rows = 3;
    input.spellcheck = false;
    input.className = 'nothing-property-text';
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
      show(next, shown) {
        show(next, shown);
        if (typeof next.value !== 'string') return;
        value = next.value;
        if (document.activeElement !== input) input.value = value;
      },
    };
  }

  function choiceField(layer: LayerRef, property: LayerProperty): Field {
    const { element, field, show } = row(layer, property);
    const select = document.createElement('select');
    select.className = 'nothing-property-choice';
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
      show(next, shown) {
        show(next, shown);
        if (typeof next.value !== 'string') return;
        value = next.value;
        select.value = value;
      },
    };
  }

  /** A value that cannot be read or set here: said, with the reason. */
  function noteField(layer: LayerRef, property: LayerProperty): Field {
    const { element, field, show } = row(layer, property);
    const note = document.createElement('span');
    note.className = 'nothing-property-note';
    note.textContent = property.reason ?? 'Cannot be set here';
    field.append(note);
    return { row: element, show };
  }

  function build(layer: LayerRef, property: LayerProperty): Field {
    if (!settable(property)) return noteField(layer, property);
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
        section.className = 'nothing-properties-section';
        section.dataset.group = property.group;
        const heading = document.createElement('h3');
        heading.className = 'nothing-properties-heading';
        heading.textContent = labelOf(property.group);
        section.append(heading);
        made.push(section);
      }
      section.append(field.row);
    }
    made.find(section => section.dataset.group === 'Transform')?.append(centerPivot);
    made.find(section => section.dataset.group === 'Geometry')?.append(resizeFrom);
    return made;
  }

  function message(text: string) {
    const element = document.createElement('p');
    element.className = 'nothing-properties-empty';
    element.textContent = text;
    body.replaceChildren(element);
    fields = new Map();
    title.textContent = 'Inspector';
    kind.textContent = '';
  }

  function previewFor(list: PropertyList) {
    const [only] = list.layers;
    if (!preview || !only || list.layers.length !== 1) return;
    if (preview.frame !== list.frame && only.properties.some(property => property.state === 'keyed')) return;
    const target = { kind: 'layer', ...only.layer } as const;
    return preview.values.find(entry => sameEditorTarget(target, { kind: 'layer', ...entry.layer }))?.values;
  }

  function showField(property: LayerProperty, list: PropertyList, values?: Record<string, PropertyValue>) {
    const current = values && Object.hasOwn(values, property.name) ? { ...property, value: values[property.name] } : property;
    fields.get(property.name)?.show(current, list);
  }

  function showPreview(next: PropertyPreview | undefined) {
    preview = next;
    body.disabled = preview?.held ?? false;
    if (!accepted || accepted.layers.length !== 1) return;
    const previous = shownValues;
    shownValues = previewFor(accepted);
    for (const property of accepted.layers[0].properties) {
      if ((previous && Object.hasOwn(previous, property.name)) || (shownValues && Object.hasOwn(shownValues, property.name)))
        showField(property, accepted, shownValues);
    }
  }

  function render(list: PropertyList) {
    accepted = list;
    shownValues = previewFor(list);
    const listed = list.layers;
    const next = layoutKey(listed, source.canvasTextEditing);
    const [only] = listed;
    if (next !== key) {
      key = next;
      mount.dataset.layers = String(listed.length);
      if (!only) message('Select a layer to see its values.');
      // TODO(editor): Show the values several layers share, and set them on each.
      else if (listed.length > 1) message(listed.length + ' layers are selected. Select one to change its values.');
      else {
        const visible = only.properties.filter(property => !source.canvasTextEditing || !property.canvasEditable);
        fields = new Map(visible.map(property => [property.name, build(only.layer, property)]));
        body.replaceChildren(...sections(visible));
      }
    }
    showPointControls();
    if (listed.length !== 1) return;
    const named = only.properties.find(property => property.name === 'name')?.value;
    title.textContent = typeof named === 'string' && named ? named : labelOf(only.kind);
    kind.textContent = labelOf(only.kind);
    for (const property of only.properties) showField(property, list, shownValues);
  }

  async function refresh() {
    const mine = ++generation;
    const atRequest = preview;
    try {
      const listed = await source.list();
      if (listed && mine === generation && !signal.aborted) {
        // The accepted list replaces the exact release at the same time as its fields.
        if (atRequest && preview === atRequest && !atRequest.held) preview = undefined;
        render(listed);
      }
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
  const unsubscribePreview = source.onPreview?.(showPreview);
  const unsubscribePointControls = source.onPointControls?.(state => {
    pointState = state;
    showPointControls();
  });
  void refresh();
  return {
    refresh,
    dispose() {
      abort.abort();
      unsubscribe();
      unsubscribePreview?.();
      unsubscribePointControls?.();
      mount.replaceChildren();
    },
  };
}
