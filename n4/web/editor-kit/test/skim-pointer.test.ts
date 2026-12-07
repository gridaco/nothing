import assert from 'node:assert/strict';
import test from 'node:test';
import { bindSkimPointer } from '../src/view/skim-pointer.ts';

function fixture(withHold = true) {
  const scope = new EventTarget();
  const plot = Object.assign(new EventTarget(), {
    getBoundingClientRect: () => ({ left: 10, top: 20, right: 110, bottom: 50 } as DOMRectReadOnly),
  });
  const abort = new AbortController();
  let held = false;
  const listeners = new Set<() => void>();
  const hold = {
    get held() { return held; },
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => { listeners.delete(listener); };
    },
  };
  const changes: (number | null)[] = [];
  const setSkim = bindSkimPointer(scope, plot, withHold ? hold : undefined,
    ([x]) => changes.push(x), () => changes.push(null), abort.signal);
  return {
    scope, plot, changes, abort, listeners, setSkim,
    hold(value: boolean) {
      held = value;
      listeners.forEach(listener => listener());
    },
  };
}

function pointer(target: EventTarget, type: string, clientX: number, relatedTarget: EventTarget | null = null) {
  target.dispatchEvent(Object.assign(new Event(type), { clientX, clientY: 30, pointerType: 'mouse', buttons: 0, relatedTarget }));
}

test('without a hold provider the skimmer follows the plot and clears on leave or blur', () => {
  const f = fixture(false);
  pointer(f.plot, 'pointermove', 40);
  pointer(f.plot, 'pointerleave', 120);
  pointer(f.plot, 'pointermove', 50);
  f.scope.dispatchEvent(new Event('blur'));
  assert.deepEqual(f.changes, [40, null, 50, null]);
  assert.equal(f.listeners.size, 0);
});

test('holds the last skim across an overlay and uses pointerup to release outside the plot', () => {
  const f = fixture();
  pointer(f.plot, 'pointermove', 40);
  f.hold(true);
  pointer(f.plot, 'pointerleave', 40);
  pointer(f.scope, 'pointerup', 150);
  assert.deepEqual(f.changes, [40]);
  f.hold(false);
  assert.deepEqual(f.changes, [40, null]);
});

test('releasing over the plot keeps the last skim until the next move', () => {
  const f = fixture();
  pointer(f.plot, 'pointermove', 40);
  f.hold(true);
  pointer(f.plot, 'pointerleave', 40);
  pointer(f.scope, 'pointermove', 150);
  pointer(f.scope, 'pointermove', 90);
  pointer(f.scope, 'pointerout', 90, f.plot);
  pointer(f.plot, 'pointermove', 90);
  f.hold(false);
  assert.deepEqual(f.changes, [40]);
  pointer(f.plot, 'pointermove', 100);
  pointer(f.plot, 'pointerleave', 115);
  assert.deepEqual(f.changes, [40, 100, null]);
});

test('the host can retarget a held skim while ordinary movement stays blocked', () => {
  const f = fixture();
  pointer(f.plot, 'pointermove', 40);
  f.hold(true);
  pointer(f.scope, 'pointermove', 90);
  pointer(f.plot, 'pointermove', 90);
  f.setSkim([70, 30]);
  f.setSkim([82, 30]);
  assert.deepEqual(f.changes, [40, 70, 82]);
  f.hold(false);
  assert.deepEqual(f.changes, [40, 70, 82]);
  pointer(f.plot, 'pointermove', 100);
  assert.deepEqual(f.changes, [40, 70, 82, 100]);
});

test('off-plot and null host targets clear the held skim', () => {
  const f = fixture();
  f.hold(true);
  f.setSkim([40, 30]);
  f.setSkim([9, 30]);
  f.setSkim([60, 30]);
  f.setSkim([60, 50]);
  f.setSkim([80, 30]);
  f.setSkim(null);
  assert.deepEqual(f.changes, [40, null, 60, null, 80, null]);
});

test('leaving the window or cancelling the pointer clears the skim on release', () => {
  for (const type of ['pointerout', 'pointercancel']) {
    const f = fixture();
    pointer(f.plot, 'pointermove', 40);
    f.hold(true);
    pointer(f.scope, type, 40);
    pointer(f.plot, 'pointerleave', 40);
    assert.deepEqual(f.changes, [40], type);
    f.hold(false);
    assert.deepEqual(f.changes, [40, null], type);
  }
});

test('window blur clears a held skim and teardown detaches the hold observer', () => {
  const f = fixture();
  pointer(f.plot, 'pointermove', 40);
  f.hold(true);
  f.scope.dispatchEvent(new Event('blur'));
  assert.deepEqual(f.changes, [40, null]);
  f.abort.abort();
  assert.equal(f.listeners.size, 0);
  f.hold(false);
  pointer(f.plot, 'pointermove', 80);
  f.setSkim([80, 30]);
  assert.deepEqual(f.changes, [40, null]);
});
