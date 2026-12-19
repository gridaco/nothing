// Receive the artwork as a consumer. Node runs the same calls checked by tsc.
import { Composition, controls, type Keys, Scene, seconds, Shot } from 'libnothing';

function refuse(edit: () => void, reason: RegExp) {
  try {
    edit();
  } catch (error) {
    if (error instanceof Error && reason.test(error.message)) return;
    throw error;
  }
  throw new Error('Accepted invalid edit, expected ' + reason);
}

export function direct(source: string, keyed: string) {
  const encode = (xml: string) => new TextEncoder().encode(xml);
  const decode = (bytes: Uint8Array) => new TextDecoder().decode(bytes);
  const bytes = encode(source);
  const info = controls(bytes);
  const eye = info.parameters.get('blink');
  if (!eye || eye.min !== 0 || eye.max !== 1 || eye.base !== 0 || eye.keyed ||
      info.parameters.size !== 1 || info.actions.join() !== 'hop' || info.parameters.has('wink')) {
    throw new Error('Unexpected local controls');
  }
  bytes.set(encode(source.replace('frame-rate="24"', 'frame-rate="48"')));
  if (info.fps?.numerator !== 24n || info.fps.denominator !== 1n ||
      controls(bytes).fps?.numerator !== 48n) throw new Error('Stale or mutable lookup');

  const mixed: Keys = [[20, 0], [seconds(1, 2), 1]];
  for (const fps of [24, 40, 48]) {
    const film = new Composition(208, 216, { fps });
    const art = encode(source.replace('frame-rate="24"', 'frame-rate="' + fps + '"'));
    const use = film.place(new Shot('bird', art, { frames: 48 }), { start: 0, duration: 48 });
    const capture = () => decode(film.files().get('main.nothing')!);
    const before = capture();
    refuse(() => use.parameter('wink', 1), /wink/);
    if (fps !== 48) refuse(() => use.parameter('blink', mixed), /increase/);
    if (capture() !== before) throw new Error('Rejected edit changed the shot');
    use.parameter('blink', fps === 48 ? mixed : [[0, 0], [8, 1]]);
    if (!capture().includes(fps === 48 ? 'blink=0@20f,1@1/2s' : 'blink=0@0f,1@8f')) {
      throw new Error('Retry did not install the selected keys');
    }
  }

  const cuts: Record<string, string> = {};
  for (const collision of [false, true]) {
    const page = new Scene(416, 216, { fps: 24 });
    page.sequence('bird.nothing', { start: 0, duration: 48 });
    const right = page.sequence('bird.nothing', { start: 0, duration: 48, at: [208, 0] });
    const parent = controls(page.freeze());
    if (parent.parameters.size || parent.actions.length) throw new Error('Discovered child controls');
    const save = () => decode(page.freeze().ncf());
    const plain = save();
    right.delay('hop', { frames: 6 });
    const delayed = save();
    if (collision) {
      const own = controls(encode(keyed));
      if (!own.parameters.get('hop')?.keyed || own.actions.join() !== 'hop') {
        throw new Error('Expected a keyed parameter and an action');
      }
      right.parameter('hop', 0);
      cuts.held = save();
      refuse(() => right.delay('hop', { frames: -1 }), /frame/);
      if (save() !== cuts.held) throw new Error('Lost held input');
      right.delay('hop', { frames: 0 });
      cuts.zero = save();
      right.delay('hop', { frames: 6 });
      right.parameter('hop', null);
      cuts.released = save();
    } else {
      cuts.plain = plain;
      cuts.delayed = delayed;
      const duplicate = () => right.parameter('blink', [[8, 1], [8, 0]]);
      refuse(duplicate, /increase/);
      if (save() !== delayed) throw new Error('Lost delay');
      right.parameter('blink', [[0, 0], [8, 1], [12, 0]]);
      cuts.blink = save();
      refuse(duplicate, /increase/);
      if (save() !== cuts.blink) throw new Error('Lost valid keys');
      right.parameter('blink', null);
      right.parameter('wink', 1);
      cuts.typo = save();
      right.parameter('wink', null);
    }
    if (save() !== delayed) throw new Error('Release changed the other input');
    right.delay('hop', { frames: 0 });
    if (save() !== plain) throw new Error('Expected original links');
    if (collision) continue;
    right.parameter('blink', mixed);
    cuts.mixed = save();
    const scale = 10n ** 30n;
    for (const [state, delta] of [['early', -1n], ['equal', 0n], ['later', 1n]] as const) {
      right.parameter('blink', [[12, 0], [seconds(scale / 2n + delta, scale), 1]]);
      cuts[state] = save();
    }
  }
  return cuts;
}
