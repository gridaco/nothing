// Author the review slates. All movement comes from Nothing's rendered scene frames.
import { execFileSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'

process.chdir(resolve(process.argv[2]))
mkdirSync('shots', { recursive: true })
const run = (tool, args) => execFileSync(tool, args, { stdio: 'inherit' })
const ffmpeg = (...args) => run('ffmpeg', ['-v', 'error', '-y', ...args])
const parts = []
let time = 0
const ink = '#141B24', white = '#FAF7EE', mint = '#83DECA', dim = '#CFD9E3', coral = '#FFAB91'
function text(x, y, size, color, title, anchor = 'start', weight = 400) {
  return `<text x="${x}" y="${y}" font-family="Arial" font-weight="${weight}" font-size="${size}" fill="${color}" text-anchor="${anchor}">${title}</text>`
}
function shot(id, chapter, title, left, right, caption, src, width, height, count, options = {}) {
  const { start = 0, slow = 1, crop, hold, fail = false, extra = false, seam = true } = options
  const x = (1600 - width) / 2, y = 554 - height / 2
  const frames = count * slow + (hold ? hold[1] : 0)
  const label = 'shots/' + id
  const badge = chapter === 5 ? 'ENSEMBLE' : `0${chapter}    /    04`
  const svg = [
    '<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="1080">',
    `<path d="M0 0H1600V1080H0Z M${x} ${y}h${width}v${height}h-${width}Z" fill-rule="evenodd" fill="${ink}"/>`,
    seam ? `<path stroke="${ink}" stroke-width="5" d="M800 ${y}v${height}"/>` : '',
    text(48, 67, 44, white, title, 'start', 700),
    text(1550, 64, 23, mint, 'CHARACTER MOTION     /     ' + badge, 'end', 700),
    text(800 - width / 4, y - 20, 28, white, left, 'middle', 700),
    text(800 + width / 4, y - 20, 28, fail ? coral : mint, right, 'middle', 700),
    text(800, y + height + 65, 30, dim, caption, 'middle'),
    ...Array.from({ length: 4 }, (_, i) =>
      `<rect x="${48 + i * 379}" y="1052" width="365" height="5" fill="${i + 1 === chapter || chapter === 5 ? mint : '#344350'}"/>`),
    '</svg>',
  ]
  writeFileSync(label + '.svg', svg.join('\n'))
  run('resvg', [label + '.svg', label + '.png'])
  const inputs = src.flatMap(name => ['-i', 'native/' + name + '.mp4'])
  const graph = src.map((_, i) =>
    `[${i}:v]trim=start_frame=${start}:end_frame=${start + count},setpts=PTS-STARTPTS,` +
    (crop ? 'crop=' + crop + ',' : '') +
    `scale=${width / src.length}:${height}:flags=lanczos,setsar=1[t${i}]`)
  const filter = [src.length === 2 ? '[t0][t1]hstack=inputs=2' : '[t0]null']
  if (slow > 1) filter.push(`setpts=${slow}*PTS,tpad=stop_mode=clone:stop=${slow},fps=24:round=up`)
  // With the installed ffmpeg, loop.start counts the first frame as 1.
  if (hold) filter.push(`loop=loop=${hold[1]}:size=1:start=${hold[0] + 1}`)
  filter.push('settb=1/24', 'setpts=N', `pad=1600:1080:${x}:${y}[mat]`)
  graph.push(filter.join(','), `[mat][${src.length}:v]overlay=repeatlast=1,format=yuv420p[v]`)
  ffmpeg(...inputs, '-i', label + '.png', '-filter_complex', graph.join(';'), '-map', '[v]',
    '-frames:v', String(frames), '-c:v', 'libx264', '-preset', 'fast', '-crf', '16',
    '-color_range', 'tv', '-g', '24', '-bf', '0', '-movflags', '+faststart', label + '.mp4')
  const actual = Number(execFileSync('ffprobe', ['-v', 'error', '-of', 'csv=p=0',
    '-show_entries', 'stream=nb_frames', label + '.mp4']))
  if (actual !== frames) throw Error(id + ' has ' + actual + ' frames, expected ' + frames)
  console.log(id, time, '+', frames)
  if (!extra) {
    parts.push({ id, chapter, start: time, frames })
    time += frames
  }
}
const close = '662:700:52:48'
shot('wave', 1, 'Interrupt the second wave', 'A    ·    Cut', 'B    ·    Four-frame fades',
  'Watch the wrist as Wren taps the button and returns to the wave. Her feet keep time.',
  ['cut', 'fade'], 1056, 792, 180)
shot('reach', 1, 'Entry and release at ¼ speed', 'A    ·    Cut', 'B    ·    Four-frame fades',
  'The fist closes on the same frame. Only the way the arm arrives and leaves changes.',
  ['cut', 'fade'], 1476, 780, 18, { crop: close, start: 207 - 76, slow: 4 })
shot('pair', 2, 'Direct two copies of one drawing', 'Wink', 'Glance left',
  'Both pairs of buns change color together. Only the left performer winks.',
  ['arcade-pair'], 1536, 736, 96, { hold: [68, 32] })
shot('duet', 2, 'Delay a single gesture', 'Original wave', 'Six frames later',
  'The raised hands move at different times. Watch the eyes blink together.',
  ['duet'], 1056, 792, 84)
shot('cup', 3, 'Carry a cup and let go', 'Matched release', 'Missed by 64 units',
  'The cup stays upright. A mismatched landing makes it jump when the hand lets go.',
  ['cup', 'cup-miss'], 1536, 724, 65, { hold: [57, 25], fail: true })
shot('foot', 3, 'Move the foot farther forward', 'Follow the shoe', 'Old shadow keys',
  'The shadow on the left moves with the shoe and stays on the floor.',
  ['foot', 'foot-stale'], 1536, 814, 49, { hold: [14, 25], fail: true })
shot('aim', 4, 'Aim through a turn', 'Original', 'Reflected parent',
  'Both arrows turn with the moving ball, even as the wrist rotates.',
  ['aim', 'aim-mirror'], 1536, 724, 45, { hold: [21, 24] })
shot('pointer', 4, 'Pass the target through the pivot', 'Original', 'Mirrored',
  'At the center there is no direction. Each pointer keeps its drawn angle for that frame.',
  ['pointer'], 1536, 768, 96, { hold: [48, 23], seam: false })
shot('ensemble', 5, 'All four in one shot', 'First tap', 'Second tap   ·   Six frames later',
  'The buttons point toward each wrist. Both shadows follow the same march.',
  ['ensemble'], 1056, 792, 76, { hold: [42, 16] })
writeFileSync('shots/order.txt', parts.map(p => `file '${p.id}.mp4'`).join('\n') + '\n')
ffmpeg('-f', 'concat', '-safe', '0', '-i', 'shots/order.txt', '-c', 'copy', '-movflags', '+faststart', 'character-motion.mp4')
writeFileSync('shots/parts.json', JSON.stringify(parts))
console.log(time, 'frames at 24 fps')
shot('late', 1, 'Repeat the edit six frames later', 'A    ·    Cut', 'B    ·    Four-frame fades',
  'Moving one play retimes the wrist, grip and light. Both waves stay on their original clock.',
  ['cut-late', 'fade-late'], 1476, 780, 18, { crop: close, start: 33, slow: 4, extra: true })
shot('unbound', 2, 'Remove both performances', 'Unbound', 'Unbound',
  'The shared color change still works. The wink and the glance are gone.',
  ['neutral'], 1536, 736, 96, { extra: true, fail: true })
shot('fixed', 4, 'Turn off aiming', 'Aiming on', 'Fixed to the wrist',
  'The arrow on the right misses as the ball crosses the arc.',
  ['aim', 'fixed'], 1536, 724, 45, { extra: true, fail: true })
shot('missing', 1, 'Leave the wave uninterrupted', 'Reach with fades', 'Reach omitted',
  'The wave and march continue. Without the reach, the hand misses the button.',
  ['fade-late', 'march'], 1476, 780, 18, { crop: close, start: 33, slow: 4, extra: true, fail: true })
