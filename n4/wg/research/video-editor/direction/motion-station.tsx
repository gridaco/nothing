// Motion Canvas 3.17.2. Use a 1280 × 720 project at 24 fps. Export frames 0–143.
// Toggle REVISED and scrub frames 10, 43, 60, 78, 84 and 108.
import {Circle, Layout, Node, Rect, Txt, makeScene2D} from '@motion-canvas/2d';
import {all, createRef, linear, waitFor} from '@motion-canvas/core';

const REVISED = false;
const seconds = (frames: number) => frames / 24;
const navy = '#102335', mint = '#83e7cc', ivory = '#fff4dc', amber = '#ffbb55';

const words = [
  {id: 'a', text: 'Next',     start: 48, end: 56},
  {id: 'b', text: ' stop,',   start: 56, end: 66},
  {id: 'c', text: ' East',    start: 66, end: 78},
  {id: 'd', text: ' Harbor.', start: 84, end: 108},
];
const split = words.findIndex(word => word.id === (REVISED ? 'c' : 'd'));
const pages = [words.slice(0, split), words.slice(split)];

export default makeScene2D(function* (view) {
  view.fill(navy).fontFamily('Arial');
  const east = createRef<Txt>();
  const destination = createRef<Txt>();
  const stage = createRef<Node>();
  const marker = createRef<Node>();

  // Only the route and its children push in. The title stays in screen space.
  view.add(
    <>
      <Layout layout gap={22} y={-205} fontSize={82} fontWeight={800}>
        <Txt ref={east} key="east" text="EAST" fill={ivory} opacity={0} />
        <Txt ref={destination} key="destination" text={REVISED ? 'QUAY' : 'HARBOR'}
             fill={mint} opacity={0} />
      </Layout>
      <Node ref={stage} key="route" y={40}>
        <Rect width={960} height={8} radius={4} fill={mint} />
        {[-400, -200, 0, 200, 400].map(x =>
          <Circle x={x} size={26} fill={navy} lineWidth={6} stroke={mint} />,
        )}
        <Node ref={marker} key="marker" x={-400}>
          <Circle size={42} fill={amber} lineWidth={6} stroke={navy} />
          <Rect y={-62} width={78} height={50} radius={10} fill={amber}>
            <Txt key="badge" text="07" fontSize={32} fontWeight={800} fill={navy} />
          </Rect>
        </Node>
      </Node>
    </>,
  );

  // globalTime is project-relative. Capture this shot's origin once.
  const origin = view.globalTime();
  const frame = () => Math.round((view.globalTime() - origin) * 24);
  const active = (start: number, end: number) => start <= frame() && frame() < end;
  for (const page of pages) {
    const first = page[0], last = page[page.length - 1];
    view.add(
      <Txt key={'page-' + first.id} y={222} fontSize={52} fontWeight={600}
           opacity={() => active(first.start, last.end) ? 1 : 0}>
        {page.map((word, i) =>
          <Txt key={word.id} text={i ? word.text : word.text.trimStart()}
               fill={() => active(word.start, word.end) ? amber : ivory} />,
        )}
      </Txt>,
    );
  }

  function* title(word: Txt, start: number) {
    yield* waitFor(seconds(start));
    yield* word.opacity(1, seconds(8), linear);
    yield* waitFor(seconds(40 - start - 8));
    yield* word.opacity(0, seconds(6), linear);
  }

  yield* all(
    title(east(), 0),
    title(destination(), REVISED ? 12 : 8),
    waitFor(seconds(24), all(
      stage().scale(1.1, seconds(72), linear),
      marker().x(REVISED ? 300 : 400, seconds(72), linear),
    )),
  );
  // For the control, replace this guard with waitFor(seconds(144)) as a
  // fourth task inside all(). The next scene then starts on frame 143.
  while (frame() < 144) yield;
});
