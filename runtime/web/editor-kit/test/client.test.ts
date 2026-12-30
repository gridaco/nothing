import assert from 'node:assert/strict';
import childProcess, { type ExecFileException, type ExecFileOptions, type SpawnOptions } from 'node:child_process';
import { EventEmitter, once } from 'node:events';
import { mkdtemp, readFile, writeFile, rm } from 'node:fs/promises';
import { syncBuiltinESMExports } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { Readable } from 'node:stream';
import test, { type TestContext } from 'node:test';
import { pathToFileURL } from 'node:url';
import type { IpcMainInvokeEvent, WebContents } from 'electron';
import { type EditorCommand, type HudView, NativeSession, RenderRequestError, SceneRenderClient } from '../src/client/index.ts';
import { messages, spawnWorker } from '../src/client/worker.ts';
import { bindViewer, type ShaderConsent } from '../src/electron/main.ts';

test('packaged workers pin media lookup and preserve platform runtime variables', async t => {
  const linuxSession = {
    HOME: '/home/editor',
    XDG_RUNTIME_DIR: '/run/user/1000',
    PULSE_SERVER: 'unix:/run/user/1000/pulse/native',
    SDL_AUDIODRIVER: 'dummy',
    WAYLAND_DISPLAY: 'wayland-0',
  };
  const windowsSession = {
    SystemRoot: 'C:\\Windows',
    LOCALAPPDATA: 'C:\\Users\\Editor\\AppData\\Local',
    TEMP: 'C:\\Users\\Editor\\AppData\\Local\\Temp',
    SDL_AUDIODRIVER: 'dummy',
  };
  const runtime = await mkdtemp(join(tmpdir(), 'nothing-runtime-'));
  t.after(() => rm(runtime, { recursive: true, force: true }));
  const platform = t.mock.property(process, 'platform', 'darwin');
  const studio = { HOME: linuxSession.HOME, NOTHING_3D: 'n3-live', NOTHING_FINAL_STORE: '/cache', NOTHING_FINAL_STORE_GB: '1' };
  t.mock.property(process, 'env', { ...linuxSession, ...windowsSession, ...studio,
    PATH: '/usr/bin', LD_LIBRARY_PATH: '/unrelated', DYLD_LIBRARY_PATH: '/unrelated' });
  const executable = join(runtime, 'nothing-host');
  const workerEnvironments: SpawnOptions['env'][] = [];
  const launcher = t.mock.method(childProcess, 'spawn',
    (_executable: string, _args: string[], options: SpawnOptions) => {
      workerEnvironments.push(options.env);
    });
  syncBuiltinESMExports();
  t.after(() => {
    launcher.mock.restore();
    syncBuiltinESMExports();
  });

  spawnWorker(executable, []);
  await writeFile(join(runtime, 'nothing-runtime.json'), '{}');
  spawnWorker(executable, []);
  platform.mock.restore();
  const linux = t.mock.property(process, 'platform', 'linux');
  spawnWorker(executable, []);
  spawnWorker('nothing-host', []);
  linux.mock.restore();
  t.mock.property(process, 'platform', 'win32');
  spawnWorker(executable, []);

  assert.deepEqual(workerEnvironments, [
    undefined, { PATH: runtime, ...studio }, { PATH: runtime, ...linuxSession }, undefined,
    { PATH: runtime, ...windowsSession },
  ]);
});

// A process fixture exercises the actual control/pixel pipes, including EOF during an image.
async function fake(body: string, run: (script: string) => Promise<void>) {
  const dir = await mkdtemp(join(tmpdir(), 'nothing-wire-'));
  try {
    const script = join(dir, 'service.mjs');
    await writeFile(script, `
      import { createInterface } from 'node:readline';
      import { existsSync, writeSync } from 'node:fs';
      import { setTimeout as delay } from 'node:timers/promises';
      const doc={sessionId:'test',revision:0,size:[1,1],protocol:6,waveforms:{},
        snapshot:{name:'fixture',duration:1,fps:[24,1],placements:[],definitions:{},fontReport:{missingFamilies:[]}}};
      for await (const line of createInterface({ input:process.stdin })) {
        const {op,id,frame,generation,command,gesture,after,measure,revision,sequence,pictureTarget,pictureTargetGeneration,enabled,previewOnly,draft,range}=JSON.parse(line);
        function send(fields) { console.log(JSON.stringify({ id,ok:true,...fields })); }
        ${body}
      }
    `);
    await run(script);
  } finally { await rm(dir, { recursive:true, force:true }); }
}

function openEditor(t: TestContext, path: string) {
  // Run the fixture through Node while exercising the client's real editor arguments and pipes.
  const spawn = childProcess.spawn;
  const launcher = t.mock.method(childProcess, 'spawn', (executable: string, args: string[], options: SpawnOptions) => {
    assert.equal(executable, process.execPath);
    assert.deepEqual(args, ['--editor', 'fixture']);
    return spawn(executable, [path, ...args], options);
  });
  syncBuiltinESMExports();
  return NativeSession.open(process.execPath, 'fixture', undefined, {editor:true}).finally(() => {
    launcher.mock.restore();
    syncBuiltinESMExports();
  });
}

const openingRequest = {
  frame: 0, generation: 1, pictureTargetGeneration: 2, pictureTarget: { kind: 'fit', width: 1, height: 1 },
} as const;

function beginEditor(t: TestContext, path: string, signal?: AbortSignal) {
  const spawn = childProcess.spawn;
  const launcher = t.mock.method(childProcess, 'spawn', (executable: string, args: string[], options: SpawnOptions) => {
    assert.equal(executable, process.execPath);
    assert.deepEqual(args, ['--editor', '--opening-picture', 'fixture']);
    return spawn(executable, [path, ...args], options);
  });
  syncBuiltinESMExports();
  try {
    return NativeSession.beginOpening(process.execPath, 'fixture', openingRequest, signal);
  } finally {
    launcher.mock.restore();
    syncBuiltinESMExports();
  }
}

async function executableFixture(t: TestContext, script: string, supportsOpening: boolean) {
  const executable = join(dirname(script), 'native.mjs');
  const launches = join(dirname(script), 'launches');
  await writeFile(executable, `
    import { appendFileSync } from 'node:fs';
    const args = process.argv.slice(2);
    appendFileSync(${JSON.stringify(launches)}, args.join(' ') + '\\n');
    if (args[0] === '--capabilities') {
      if (${supportsOpening}) console.log(JSON.stringify({openingPicture:true}));
      else process.exitCode = 1;
    } else if (args.includes('--opening-picture') && !${supportsOpening}) {
      process.exitCode = 1;
    } else {
      await import(${JSON.stringify(pathToFileURL(script).href)});
    }
  `);
  const stagedClosed = Promise.withResolvers<void>();
  const { execFile, spawn } = childProcess;
  const probe = t.mock.method(childProcess, 'execFile', (file: string, args: string[], options: ExecFileOptions,
    callback: (error: ExecFileException | null, stdout: string, stderr: string) => void) => {
    assert.equal(file, executable);
    return execFile(process.execPath, [executable, ...args], { ...options, encoding: 'utf8' }, callback);
  });
  const worker = t.mock.method(childProcess, 'spawn', (file: string, args: string[], options: SpawnOptions) => {
    assert.equal(file, executable);
    const child = spawn(process.execPath, [executable, ...args], options);
    if (args.includes('--opening-picture')) child.once('close', () => stagedClosed.resolve());
    return child;
  });
  syncBuiltinESMExports();
  t.after(() => {
    probe.mock.restore();
    worker.mock.restore();
    syncBuiltinESMExports();
  });
  return { executable, launches, stagedClosed: stagedClosed.promise };
}

function fixtureBinding(executable: string, shaders?: ShaderConsent) {
  const handlers = new Map<string, Parameters<WebContents['ipc']['handle']>[1]>();
  const mainFrame = { url: 'file:///fixture.html' };
  const events = new EventEmitter();
  const contents = Object.assign(new EventEmitter(), {
    mainFrame, isDestroyed: () => false, send: (channel: string) => events.emit(channel),
    ipc: { handle: handlers.set.bind(handlers) },
  }) as unknown as WebContents;
  const viewer = bindViewer(contents, { executable, project: 'fixture', rendererURL: mainFrame.url, editor: true, shaders });
  return {
    invoke(op: string, ...args: unknown[]) {
      return handlers.get('nothing.viewer.' + op)!({ senderFrame: mainFrame } as IpcMainInvokeEvent, ...args);
    },
    allowShaders: viewer.allowShaders,
    /** Something new to load has been told to the window. */
    changed: () => once(events, 'nothing.viewer.inputsChanged'),
    dispose: () => viewer({ closingWindow: true }),
  };
}

test('the Electron binding opens an older sidecar once per grant with ordinary inspection', async t => {
  await fake(`
    if (op === 'inspect') send({...doc,editable:true});
    if (op === 'close') { send({}); break; }
  `, async script => {
    const { executable, launches } = await executableFixture(t, script, false);
    for (let view = 0; view < 2; view++) {
      const bridge = fixtureBinding(executable);
      try {
        const [picture, document] = await Promise.all([
          bridge.invoke('openingPicture', openingRequest), bridge.invoke('inspect'),
        ]);
        assert.equal(picture, null);
        assert.equal(document.sessionId, 'test');
      } finally { await bridge.dispose(); }
    }
    assert.equal(await readFile(launches, 'utf8'), '--capabilities\n--editor fixture\n--editor fixture\n');
  });
});

test('the Electron binding retains the failure of the attempt that supplied the opening picture', async t => {
  const failure = {
    message: 'A later source failed validation',
    diagnostics: [{ code: 'source_open_failed', phase: 'capture', message: 'A later source failed validation' }],
  };
  await fake(`
    if (op === 'openingpicture') {
      send({openingId:id,frame,generation,pictureTargetGeneration,width:1,height:1,bytes:4});
      writeSync(3,Buffer.from([10,20,30,255]));
    }
    if (op === 'inspect' && process.argv.includes('--opening-picture')) {
      const failure = ${JSON.stringify(failure)};
      send({ok:false,error:failure.message,diagnostics:failure.diagnostics});
      process.stdin.destroy();
      break;
    }
    if (op === 'inspect') send({...doc,editable:true});
    if (op === 'reopen') {
      send({...doc,editable:true,revision:1,frame:0,generation:0,width:1,height:1,bytes:4,
        change:{fromRevision:0,toRevision:1,timeline:{kind:'unknown'},damage:{picture:{kind:'all'},audio:{kind:'none'}}}});
      writeSync(3,Buffer.alloc(4));
    }
    if (op === 'close') { send({}); break; }
  `, async script => {
    const { executable, launches, stagedClosed } = await executableFixture(t, script, true);
    const bridge = fixtureBinding(executable);
    try {
      const picture = await bridge.invoke('openingPicture', openingRequest);
      assert.deepEqual(picture.rgba, Uint8Array.of(10, 20, 30, 255));
      await stagedClosed;
      assert.deepEqual(await bridge.invoke('inspect'), { renderFailure: failure });
      assert.equal(await readFile(launches, 'utf8'), '--capabilities\n--editor --opening-picture fixture\n');
      const reopened = await bridge.invoke('reopen');
      assert.equal(reopened.revision, 1);
      assert.equal((await bridge.invoke('inspect')).revision, 1);
      await bridge.invoke('close');
      assert.equal((await bridge.invoke('inspect')).revision, 0);
    } finally { await bridge.dispose(); }
  });
});

test('the Electron binding asks about shaders before the window gets the project', async t => {
  await fake(`
    const allowed = process.argv.includes('--allow-shaders');
    if (op === 'openingpicture') send({openingId:id,frame,generation,pictureTargetGeneration,bytes:0,empty:true});
    if (op === 'inspect') send({...doc,editable:true,shaders:{files:['/film/ink.wgsl'],allowed}});
    if (op === 'close') { send({}); break; }
  `, async script => {
    const { executable, launches } = await executableFixture(t, script, true);
    const first = '--editor --opening-picture fixture\n', again = '--editor --allow-shaders fixture\n';
    const known = '--editor --opening-picture --allow-shaders fixture\n';
    for (const [allowed, answer, runs, questions] of [
      [false, true, first + again, 1], [false, false, first, 1], [true, false, known, 0], [undefined, false, first, 0],
    ] as const) {
      await writeFile(launches, '');
      const asked: (readonly string[])[] = [];
      const bridge = fixtureBinding(executable, allowed === undefined ? undefined : {
        allowed, async ask(files) { asked.push(files); return answer; },
      });
      try {
        const [picture, document] = await Promise.all([
          bridge.invoke('openingPicture', openingRequest), bridge.invoke('inspect'),
        ]);
        assert.equal(picture, null);
        assert.deepEqual(document.shaders, { files: ['/film/ink.wgsl'], allowed: allowed || answer });
        assert.deepEqual(asked, Array(questions).fill(['/film/ink.wgsl']));
        assert.equal((await readFile(launches, 'utf8')).replace('--capabilities\n', ''), runs);
        // An answer counts for one opening. The host decides how long it keeps it.
        await bridge.invoke('close');
        await bridge.invoke('inspect');
        assert.equal(asked.length, 2 * questions);
      } finally { await bridge.dispose(); }
    }
  });
});

test('the Electron binding asks once about a shader that comes into the open project', async t => {
  await fake(`
    if (op === 'inspect') send({...doc,editable:true});
    if (op === 'seek') send({ok:false,error:'may not run',
      diagnostics:[{code:'shader_refused',phase:'render',message:'may not run',source:{file:'/film/ink.wgsl'}}]});
    if (op === 'allowshaders' && revision === undefined) {
      send({});
      console.log(JSON.stringify({event:'inputsChanged',revision:0}));
    }
    if (op === 'close') { send({}); break; }
  `, async script => {
    const { executable } = await executableFixture(t, script, false);
    const asked: (readonly string[])[] = [];
    const answer = Promise.withResolvers<boolean>();
    const bridge = fixtureBinding(executable, {
      allowed: false, ask(files) { asked.push(files); return answer.promise; },
    });
    try {
      assert.equal((await bridge.invoke('inspect')).shaders, undefined);
      assert.equal(asked.length, 0);
      const changed = bridge.changed();
      for (const generation of [1, 2]) {
        const { renderFailure } = await bridge.invoke('seek', 0, generation);
        assert.equal(renderFailure.message, 'may not run');
      }
      answer.resolve(true);
      await changed;
      assert.deepEqual(asked, [['/film/ink.wgsl']]);
      // The person can also say so without being asked.
      const again = bridge.changed();
      await bridge.allowShaders();
      await again;
    } finally { await bridge.dispose(); }
  });
});

test('an opening picture arrives while editor acceptance still waits', async t => {
  await fake(`
    if (op === 'openingpicture' && id === 1 && revision === undefined && pictureTarget.kind === 'fit') {
      send({openingId:id,frame,generation,pictureTargetGeneration,width:1,height:1,bytes:4});
      writeSync(3,Buffer.from([10,20,30,255]));
    }
    if (op === 'inspect' && id === 2) {
      while (!existsSync(new URL('accepted', import.meta.url))) await delay(10);
      send({...doc,editable:true});
    }
    if (op === 'close') { send({}); break; }
  `, async path => {
    const opening = beginEditor(t, path);
    const result = opening.ready.then(session => ({ session, error: undefined }), error => ({ session: undefined, error }));
    const gate = join(dirname(path), 'accepted');
    let accepted = false;
    void result.then(() => { accepted = true; });
    try {
      const preview = await opening.picture;
      assert.deepEqual(preview, { openingId: 1, frame: 0, generation: 1,
        pictureTargetGeneration: 2, width: 1, height: 1, rgba: Uint8Array.of(10, 20, 30, 255) });
      assert.equal(accepted, false);
      await writeFile(gate, '');
      const { session, error } = await result;
      assert.ifError(error);
      assert.equal(session?.document.revision, 0);
      assert.equal(session?.document.editable, true);
    } finally {
      await writeFile(gate, '');
      await opening.close();
    }
  });
});

test('an unavailable opening picture leaves a late inspection failure authoritative', async t => {
  await fake(`
    if (op === 'openingpicture') send({openingId:id,frame,generation,pictureTargetGeneration,bytes:0,empty:true});
    if (op === 'inspect') send({ok:false,error:'later source failed validation'});
  `, async path => {
    const opening = beginEditor(t, path);
    const rejection = assert.rejects(opening.ready, /later source failed validation/);
    try {
      assert.equal(await opening.picture, null);
      await rejection;
    } finally { await opening.close(); }
  });
});

test('an editor can be accepted without an opening picture', async t => {
  await fake(`
    if (op === 'openingpicture') send({openingId:id,frame,generation,pictureTargetGeneration,bytes:0,empty:true});
    if (op === 'inspect') send({...doc,editable:true});
    if (op === 'close') { send({}); break; }
  `, async path => {
    const opening = beginEditor(t, path);
    try {
      const [picture, session] = await Promise.all([opening.picture, opening.ready]);
      assert.equal(picture, null);
      assert.equal(session.document.sessionId, 'test');
      assert.equal(session.document.revision, 0);
      assert.equal(session.document.editable, true);
    } finally { await opening.close(); }
  });
});

test('an empty opening picture must still match the requested generation', async t => {
  await fake(`
    if (op === 'openingpicture') send({openingId:id,frame,generation:generation+1,pictureTargetGeneration,bytes:0,empty:true});
    if (op === 'inspect') send({...doc,editable:true});
    if (op === 'close') { send({}); break; }
  `, async path => {
    const opening = beginEditor(t, path);
    try {
      await Promise.all([assert.rejects(opening.picture, /mismatched opening picture/), opening.ready]);
    } finally { await opening.close(); }
  });
});

test('a worker exiting without inspection fails the opening even after delivering a picture', async t => {
  await fake(`
    if (op === 'openingpicture') {
      send({openingId:id,frame,generation,pictureTargetGeneration,width:1,height:1,bytes:4});
      writeSync(3,Buffer.from([10,20,30,255]));
    }
    if (op === 'inspect') { process.stdin.destroy(); break; }
  `, async path => {
    const opening = beginEditor(t, path);
    const rejection = assert.rejects(opening.ready, /Nothing process closed \(0\)/);
    try {
      assert.deepEqual((await opening.picture)?.rgba, Uint8Array.of(10, 20, 30, 255));
      await rejection;
    } finally { await opening.close(); }
  });
});

test('aborting an editor open sends close and rejects an inspection that was already in flight', async t => {
  await fake(`
    if (op === 'openingpicture') send({openingId:id,frame,generation,pictureTargetGeneration,bytes:0,empty:true});
    if (op === 'close') {
      console.log(JSON.stringify({id:2,ok:true,...doc,editable:true}));
      send({});
      break;
    }
  `, async path => {
    const cancellation = new AbortController();
    const opening = beginEditor(t, path, cancellation.signal);
    const rejection = assert.rejects(opening.ready, /Nothing session disposed/);
    try {
      assert.equal(await opening.picture, null);
      cancellation.abort();
      await rejection;
    } finally { await opening.close(); }
  });
});

test('malformed host inspection fails before opening', async () => {
  await fake("doc.snapshot.placements.push({name:'missing ranges'});send(doc)", async path => {
    await assert.rejects(NativeSession.open(process.execPath,path), /inspection/);
  });
});
test('host inspection requires a font report with valid use sites', async () => {
  for (const setup of [
    'delete doc.snapshot.fontReport',
    "doc.snapshot.fontReport.missingFamilies = [{family:'Caption',uses:[{file:'card.nothing'}]}]",
  ]) {
    await fake(`${setup};send(doc)`, async path => {
      await assert.rejects(NativeSession.open(process.execPath, path), /inspection/);
    });
  }
});
test('truncated payload rejects a pending seek and releases the worker', async () => {
  await fake(`if(op==='inspect')send(doc);
    if(op==='seek'){send({revision:0,frame,generation,width:1,height:1,bytes:4});writeSync(3,Buffer.alloc(2));process.exit(0);}`, async path => {
    const s = await NativeSession.open(process.execPath,path);
    await assert.rejects(s.seek(0), /Truncated|closed/);
    await s.closed;
  });
});

test('audition uses an explicit revision for a cue and sends a revision-independent stop', async () => {
  await fake(`
    if (op === 'inspect') send({...doc, supportsAudioSkim: true});
    if (op === 'audition') send({ sequence, status:
      frame === 0 && revision === 0 ? 'scheduled' : frame === null && revision === undefined ? 'silent' : 'wrong request' });
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await NativeSession.open(process.execPath, path);
    try {
      assert.equal(session.document.supportsAudioSkim, true);
      await session.audition({ frame: 0, sequence: 1, revision: 0 });
      await session.audition({ frame: null, sequence: 2 });
      await assert.rejects(session.audition({ frame: 0, sequence: 3, revision: 2 }), /mismatched audio skim/);
    } finally { await session.close(); }
  });
});

test('live audio levels accept a revision-independent stereo peak pair', async () => {
  await fake(`
    if (op === 'inspect') send({...doc, supportsAudioLevels: true});
    if (op === 'audiolevels') send({peaks: revision === undefined && id === 2 ? [0.5, 0.25] : [0.5, -1]});
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await NativeSession.open(process.execPath, path);
    try {
      assert.equal(session.document.supportsAudioLevels, true);
      assert.deepEqual(await session.audioLevels(), [0.5, 0.25]);
      await assert.rejects(session.audioLevels(), /Invalid Nothing audio levels/);
    } finally { await session.close(); }
  });
});

test('loop playback uses an acknowledged boolean independent of revision and generation', async () => {
  await fake(`
    if (op === 'inspect') send({...doc, supportsLoopPlayback: true});
    if (op === 'setloopplayback') {
      if (revision !== undefined || generation !== undefined || typeof enabled !== 'boolean') {
        send({ok:false, error:'wrong loop playback request'});
      } else {
        send({bytes:0, loopPlayback:id === 4 ? !enabled : enabled});
      }
    }
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await NativeSession.open(process.execPath, path);
    try {
      assert.equal(session.document.supportsLoopPlayback, true);
      await assert.rejects(session.setLoopPlayback(true, 'previous-session'), /session changed/i);
      assert.equal(await session.setLoopPlayback(true), true);
      assert.equal(await session.setLoopPlayback(false), false);
      await assert.rejects(session.setLoopPlayback(true), /loop playback/i);
    } finally { await session.close(); }
  });
});

test('an older sidecar keeps playback available without a loop setting', async () => {
  await fake(`
    if (op === 'inspect') send(doc);
    if (op === 'setloopplayback') send({bytes:0, loopPlayback:enabled});
    if (op === 'play' || op === 'pause') send({});
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await NativeSession.open(process.execPath, path);
    try {
      assert.equal(session.document.supportsLoopPlayback, undefined);
      await assert.rejects(session.setLoopPlayback(true), /loop playback is unavailable/i);
      await session.play(0, 1);
      await session.pause(2);
    } finally { await session.close(); }
  });
});

test('an older editable sidecar can open without accepting addressed hover commands', async t => {
  await fake(`
    if (op === 'inspect') send({...doc, editable: true});
    if (op === 'editor') throw new Error('Unexpected editor request');
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await openEditor(t, path);
    try {
      assert.equal(session.document.supportsAddressedHover, undefined);
      await assert.rejects(session.editor({op: 'setHover', revision: 0, frame: 0,
        layer: {occurrence: 'V1:card@0', layers: [0]}}), /addressed hover is unavailable/i);
    } finally { await session.close(); }
  });
});

test('only an empty stopped reply from the requested generation reports natural completion', async () => {
  await fake(`
    if (op === 'inspect') send(doc);
    if (op === 'next') {
      const reply = { generation, playing: false, bytes: 0, ended: true };
      if (generation === 2) delete reply.ended;
      if (generation === 3) reply.generation++;
      if (generation === 4) reply.playing = true;
      if (generation === 5) reply.ended = false;
      if (generation === 6) Object.assign(reply, { frame: 0, width: 1, height: 1, bytes: 4 });
      send(reply);
      if (reply.bytes) writeSync(3, Buffer.alloc(4));
    }
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await NativeSession.open(process.execPath, path);
    try {
      assert.deepEqual(await session.next(1), { picture: null, playing: false, ended: true });
      assert.deepEqual(await session.next(2), { picture: null, playing: false });
      for (const generation of [3, 4, 5, 6])
        await assert.rejects(session.next(generation), /invalid host playback completion/i);
    } finally { await session.close(); }
  });
});

test('tentative pictures carry their own identity without advancing the accepted document', async t => {
  await fake(`
    doc.editable = process.argv[2] === '--editor';
    if (op === 'inspect') send(doc);
    if (op === 'editorpreview') {
      if (after === 3) { send({empty:true}); continue; }
      send({sessionId:doc.sessionId,revision:0,frame,generation:0,width:1,height:1,bytes:4,
        gesture:after === 1 ? gesture + 1 : gesture, sequence:2,
        timing:measure ? {setupUs:7,composeUs:17,submitAndReadbackUs:13} : undefined});
      writeSync(3, Buffer.from([102, 110, 0, 255]));
    }
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await openEditor(t, path);
    try {
      const picture = await session.editorPreview(0, 0, 12, 0);
      assert.equal(picture?.sessionId, session.document.sessionId);
      assert.equal(picture?.gesture, 12);
      assert.equal(picture?.sequence, 2);
      assert.deepEqual(picture?.rgba, Uint8Array.of(102, 110, 0, 255));
      assert.equal(picture?.timing, undefined);
      const measured = await session.editorPreview(0, 0, 12, 0, true);
      assert.ok(measured?.timing);
      assert.equal(measured.timing.setupUs, 7);
      assert.equal(measured.timing.composeUs, 17);
      assert.equal(measured.timing.submitAndReadbackUs, 13);
      assert.ok(measured.timing.nativePullMs > 0);
      assert.equal(session.document.revision, 0);
      await assert.rejects(session.editorPreview(0, 0, 12, 1), /mismatched editor preview/);
      await assert.rejects(session.editorPreview(0, 0, 12, 2), /mismatched editor preview/);
      assert.equal(await session.editorPreview(0, 0, 12, 3), null);
    } finally { await session.close(); }
  });
});

test('a request says whether its pictures may be drafts, and is quiet where they may not', async t => {
  await fake(`
    const { openingPicture, ...said } = JSON.parse(line);
    if (op === 'inspect') send({...doc,editable:true,supportsPlaybackRange:true});
    if (op === 'seek' || op === 'editorpreview') {
      send({sessionId:doc.sessionId,revision:0,frame,generation:generation ?? 0,width:1,height:1,bytes:4,
        pictureTargetGeneration, gesture, sequence:2,
        render:{painter:'gpu',fidelity:draft === true ? 'draft' : 'draft' in said ? 'refused' : 'raster'}});
      writeSync(3, Buffer.from([previewOnly ? 1 : 0, 0, 0, 255]));
    }
    if (op === 'play') send(draft === true && (!range || range[1] === 9) ? {} : {ok:false,error:'no drafts'});
    if (op === 'close') { send({}); break; }
  `, async script => {
    const { executable } = await executableFixture(t, script, false);
    const bridge = fixtureBinding(executable);
    const fidelity = async (op: string, ...args: unknown[]) => (await bridge.invoke(op, ...args)).render.fidelity;
    const target = { pictureTarget: { kind: 'native' }, pictureTargetGeneration: 1 };
    try {
      await bridge.invoke('inspect');
      assert.equal(await fidelity('seek', 3, 1), 'raster');
      assert.equal(await fidelity('seek', 3, 1, true, target), 'raster');
      assert.equal(await fidelity('seek', 3, 1, { draft: true }), 'draft');
      const hovered = await bridge.invoke('seek', 3, 1, true, { ...target, draft: true });
      assert.deepEqual([hovered.render.fidelity, hovered.pictureTargetGeneration, hovered.rgba[0]], ['draft', 1, 1]);
      assert.equal(await fidelity('editorPreview', 0, 3, 7, 0), 'raster');
      assert.equal(await fidelity('editorPreview', 0, 3, 7, 0, true), 'raster');
      assert.equal(await fidelity('editorPreview', 0, 3, 7, 0, false, true), 'draft');
      await bridge.invoke('play', 3, 2, { ...target, draft: true });
      await bridge.invoke('play', 3, 2, 0, 9, { draft: true });
      await assert.rejects(bridge.invoke('play', 3, 2, target), /no drafts/);
      await assert.rejects(bridge.invoke('seek', 3, 1, {}), /Invalid viewer picture target/);
      await assert.rejects(bridge.invoke('editorPreview', 0, 3, 7, 0, false, true, true), /Invalid viewer arguments/);
    } finally { await bridge.dispose(); }
  });
});

test('HUD replies preserve the pose sampled by the raster', async t => {
  await fake(`
    if (op === 'inspect') send({...doc,editable:true});
    if (op === 'hud') send({empty:true,hudVersion:7,transform:{
      gesture:3,sequence:2,matrix:frame===0 ? [[1,0,10],[0,1,20]] : [[1,0,10]]
    }});
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await openEditor(t, path);
    try {
      assert.deepEqual(await session.hud(0, 0), {
        hudVersion: 7, transform: { gesture: 3, sequence: 2, matrix: [[1, 0, 10], [0, 1, 20]] }, tile: null,
      });
      await assert.rejects(session.hud(0, 1), /Invalid host HUD transform/);
    } finally { await session.close(); }
  });
});

test('a HUD tile can be longer than a picture, and a session closes after a reply that is too long', async t => {
  await fake(`
    if (op === 'inspect') send({...doc,editable:true});
    if (op === 'hud' || op === 'seek') {
      const width = op === 'seek' ? 8193 : 16384 + frame;
      send({revision:0,frame,generation:generation ?? 0,width,height:1,bytes:width*4,x:0,y:0,hudVersion:1});
      writeSync(3,Buffer.alloc(width*4));
    }
    if (op === 'close') { send({}); break; }
  `, async path => {
    const view: HudView = { scale: 1, origin: [0, 0], size: [16_384, 1], density: 1 };
    const tooLong = [
      (session: NativeSession) => session.hud(0, 1, view),
      (session: NativeSession) => session.seek(0, 1),
    ];
    for (const ask of tooLong) {
      const session = await openEditor(t, path);
      try {
        assert.equal((await session.hud(0, 0, view)).tile?.width, 16_384);
        await assert.rejects(ask(session), /Invalid host width/);
      } finally { await session.close(); }
    }
  });
});

test('native change notices survive late subscription and interleave with ordinary replies', async () => {
  await fake(`
    if (op === 'inspect') {
      console.log(JSON.stringify({event:'inputsChanged',revision:0}));
      send(doc);
    }
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await NativeSession.open(process.execPath, path);
    try {
      let calls = 0;
      const unsubscribe = session.onProjectChange(() => { calls++; });
      assert.equal(calls, 1);
      assert.equal((await session.inspect()).revision, 0);
      assert.equal(calls, 2);
      unsubscribe();
      await session.inspect();
      await session.inspect();
      assert.equal(calls, 2);
      session.onProjectChange(() => { calls++; });
      assert.equal(calls, 3);
    } finally { await session.close(); }
  });
});

test('an invalid damage interval cannot advance the accepted revision', async () => {
  await fake(`
    if (op === 'inspect') send(doc);
    if (op === 'reopen') {
      send({...doc, revision:1, frame:0, generation:0, width:1, height:1, bytes:4,
        change:{fromRevision:0,toRevision:1,timeline:{kind:'unknown'},damage:{picture:{kind:'ranges',ranges:[[4,8],[6,9]]},audio:{kind:'none'}}}});
      writeSync(3,Buffer.alloc(4));
    }
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await NativeSession.open(process.execPath, path);
    try {
      await assert.rejects(session.reopen(), /revision change/);
      assert.equal(session.document.revision, 0);
    } finally { await session.close(); }
  });
});

test('occurrence evidence must address a unique current row within its half-open interval', async () => {
  await fake(`
    const path = 'V1:opening@1';
    const audio = 'A1:voice@1';
    doc.snapshot.duration = 4;
    doc.snapshot.placements = [path, audio].map((path,i) => ({
      name:i?'voice':'opening', path, track:i?'A1':'V1', local:[1,4], project:[1,4]
    }));
    if (op === 'inspect') send(doc);
    if (op === 'reopen') {
      const entry = {path,ranges:[[1,4]]};
      const examples = [[{...entry,path:'V1:missing@0'}], [{...entry,ranges:[[0,4]]}],
        [entry,entry], [{...entry,path:audio}], [entry]];
      send({...doc,revision:1,frame:1,generation:0,width:1,height:1,bytes:4,
        change:{fromRevision:0,toRevision:1,damage:{picture:{kind:'all'},audio:{kind:'none'}},
        timeline:{kind:'known',occurrences:[entry],thumbnails:examples[frame]}}});
      writeSync(3,Buffer.alloc(4));
    }
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await NativeSession.open(process.execPath, path);
    try {
      for (const fixture of [0,1,2,3]) {
        await assert.rejects(session.reopen(fixture), /revision change/);
        assert.equal(session.document.revision, 0);
      }
      assert.equal((await session.reopen(4)).revision, 1);
    } finally { await session.close(); }
  });
});

test('scoped transform replies carry typed modes and nonempty in-film intervals', async t => {
  await fake(`
    doc.editable = process.argv[2] === '--editor';
    doc.snapshot.duration = 24;
    if (op === 'inspect') send(doc);
    if (op === 'editor') {
      const layer = {occurrence:'V1:card@0',layers:[0]};
      const kind = command.pointer === 0 ? 'resizeGeometry' :
        command.pointer === 7 ? ['resizeGeometry'] : 'move';
      const affectedFrames = [[0,24],[12,13],[12,12],[13,12],[-1,12],[12,25],[0,0.5]][command.pointer] ?? [12,13];
      const transform = {gesture:3,sequence:1,layer,kind,edge:[0,0],
        matrix:command.pointer === 0 ? undefined : [[1,0,0],[0,1,0]],
        from:[0,0],center:[0,0],anchor:[0,0],held:[0,0],affectedFrames};
      const state = {sessionId:doc.sessionId,revision:0,hudVersion:3,frame:12,scope:'root',
        selection:null,selections:[],selectionSource:null,hud:null,marquee:null,hover:null,
        tracks:[],dirty:false,conflict:false,placementMove:null,transform,handle:null,
        resizeMode:command.pointer === 8 ? ['geometryAtPlayhead'] : 'geometryAtPlayhead',canUndo:false,canRedo:false};
      send({result:{state,change:null}});
    }
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await openEditor(t, path);
    try {
      const sample = (pointer: number) => session.editor({op:'viewportInput', phase:'move',
        revision:0, frame:12, pointer, point:[12,24], travel:24});
      const projected = await sample(0);
      assert.ok('result' in projected);
      assert.equal(projected.result.state.transform?.kind, 'resizeGeometry');
      assert.equal(projected.result.state.transform?.matrix, undefined);
      assert.deepEqual(projected.result.state.transform?.affectedFrames, [0,24]);
      const keyed = await sample(1);
      assert.ok('result' in keyed);
      assert.deepEqual(keyed.result.state.transform?.affectedFrames, [12,13]);
      for (const pointer of [2,3,4,5,6,7,8])
        await assert.rejects(sample(pointer), /editor result for viewportInput/);
    } finally { await session.close(); }
  });
});

test('editable host validates viewport gestures, interaction feedback, transitions and HUD bounds', async t => {
  await fake(`
    doc.editable = process.argv[2] === '--editor';
    if (op === 'inspect') send(doc);
    if (op === 'editor') {
      const state = {sessionId:doc.sessionId, revision:0, hudVersion:3, frame:0, scope:'root',
        selection:null, selections:[], selectionSource:null, hud:null, marquee:null, hover:null,
        tracks:[], dirty:false, conflict:false, placementMove:null, transform:null, handle:null,
        canUndo:false, canRedo:false};
      if (command.op === 'beginTextEdit') {
        const feedback = {kind:'rejection',code:'unsupportedCanvasText',
          message:command.layer ? ' ' : 'Text with named spans can’t be edited on the canvas yet.'};
        send({result:{state,change:null,feedback}});
        continue;
      }
      if (command.op === 'viewportInput') {
        if (command.phase === 'move') {
          const layer = {occurrence:'V1:card@0',layers:[0]};
          const transform = {gesture:3,sequence:1,layer,kind:'move',edge:[0,0],
            matrix:[[1,0,0],[0,1,0]],from:[0,0],center:[0,0],anchor:[0,0],held:[0,0],
            previewValues:[{layer,values:{position:command.pointer === 7 ? [12,24] : [12,null]}}]};
          send({result:{state:{...state,transform},change:null}});
          continue;
        }
        const viewportGesture = {pointer:command.pointer,kind:'pending',marqueeOnDrag:true,
          dragThreshold:command.pointer === 7 ? 4 : -1};
        send({result:{state:{...state,viewportGesture},change:null}});
        continue;
      }
      const change = {fromRevision:0,toRevision:1,timeline:{kind:'unknown'},
        damage:{picture:{kind:'all'},audio:{kind:'none'}}};
      send({...doc,revision:1,frame:0,generation:0,width:1,height:1,bytes:4,change,
        result:{state,change}});
      writeSync(3,Buffer.alloc(4));
    }
    if (op === 'hud') {
      send({revision:0,frame,generation:0,width:1,height:1,bytes:4,x:1,y:0,hudVersion:3});
      writeSync(3,Buffer.alloc(4));
    }
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await openEditor(t, path);
    try {
      const press = {op:'viewportInput', phase:'down', revision:0, frame:0, pointer:7,
        point:[0,0], pixel:1, time:0} as const;
      const reply = await session.editor({...press, point:[...press.point]});
      assert.ok('result' in reply);
      assert.deepEqual(reply.result.state.viewportGesture,
        {pointer:7, kind:'pending', marqueeOnDrag:true, dragThreshold:4});
      await assert.rejects(session.editor({...press, point:[...press.point], pointer:8}), /editor result for viewportInput/);
      const move = {op:'viewportInput', phase:'move', revision:0, frame:0, pointer:7,
        point:[12,24] as [number, number], travel:24} as const;
      const moved = await session.editor(move);
      assert.ok('result' in moved);
      assert.deepEqual(moved.result.state.transform?.previewValues,
        [{layer:{occurrence:'V1:card@0',layers:[0]},values:{position:[12,24]}}]);
      await assert.rejects(session.editor({...move, pointer:8}), /editor result for viewportInput/);
      const edit = {op:'beginTextEdit',revision:0,frame:0} as const;
      const refused = await session.editor(edit);
      assert.ok('result' in refused);
      assert.equal(refused.transition, undefined);
      assert.deepEqual(refused.result.feedback, {
        kind:'rejection', code:'unsupportedCanvasText',
        message:'Text with named spans can’t be edited on the canvas yet.',
      });
      await assert.rejects(session.editor({...edit,layer:{occurrence:'V1:card@0',layers:[0]}}),
        /editor result for beginTextEdit/);
      await assert.rejects(session.editor({op:'undo',revision:0}), /editor result/);
      assert.equal(session.document.revision, 0);
      await assert.rejects(session.hud(0, 0), /mismatched HUD tile/);
    } finally { await session.close(); }
  });
});

test('every edit that places a layer may say which values it wrote', async t => {
  await fake(`
    doc.editable = process.argv[2] === '--editor';
    if (op === 'inspect') send(doc);
    if (op === 'editor') {
      const change = {fromRevision:doc.revision,toRevision:++doc.revision,timeline:{kind:'unknown'},
        damage:{picture:{kind:'all'},audio:{kind:'none'}}};
      const state = {sessionId:doc.sessionId, revision:doc.revision, hudVersion:3, frame:0, scope:'root',
        selection:null, selections:[], selectionSource:null, hud:null, marquee:null, hover:null,
        tracks:[], dirty:false, conflict:false, placementMove:null, transform:null, handle:null,
        canUndo:true, canRedo:false};
      const transformValues = [{layer:{occurrence:'V1:card@0',layers:[0]},values:{position:[12,24]}}];
      send({...doc,frame:0,generation:0,width:1,height:1,bytes:4,change,result:{state,change,transformValues}});
      writeSync(3,Buffer.alloc(4));
    }
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await openEditor(t, path);
    try {
      const layer = {occurrence:'V1:card@0',layers:[0]};
      const edits: ((revision: number) => EditorCommand)[] = [
        revision => ({op:'nudgeSelection', revision, frame:0, delta:[1,0]}),
        revision => ({op:'transformLayer', revision, frame:0, layer, matrix:[[1,0,5],[0,1,0]]}),
        revision => ({op:'finishTransform', revision}),
        revision => ({op:'viewportInput', phase:'up', revision, frame:0, pointer:7, point:[0,0], travel:9, time:0}),
        revision => ({op:'centerPivot', revision}),
        revision => ({op:'setGeometryAnchor', revision, anchor:[0,0]}),
      ];
      for (const [revision, edit] of edits.entries()) {
        const reply = await session.editor(edit(revision));
        assert.ok('result' in reply && 'transformValues' in reply.result);
        assert.deepEqual(reply.result.transformValues, [{layer,values:{position:[12,24]}}]);
        assert.equal(session.document.revision, revision + 1);
      }
      await assert.rejects(session.editor({op:'undo',revision:edits.length}), /editor result for undo/);
    } finally { await session.close(); }
  });
});

test('a typed render failure consumes no picture and the next frame retains diagnostics', async () => {
  const diagnostic = { code: 'gpuArtFailure', phase: 'render', message: 'GPU artwork failed' };
  await fake(`
    const diagnostic = ${JSON.stringify(diagnostic)};
    if (op === 'inspect') send(doc);
    if (op === 'seek' && generation === 1) send({ok:false,error:diagnostic.message,diagnostics:[diagnostic],bytes:0});
    if (op === 'seek' && generation === 2) {
      send({revision:0,frame,generation,width:1,height:1,bytes:4,
        render:{painter:'gpu',fidelity:'preview'},diagnostics:[{...diagnostic,recovery:'device_recreated'}]});
      writeSync(3,Buffer.from([11,22,33,255]));
    }
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await NativeSession.open(process.execPath, path);
    try {
      await assert.rejects(session.seek(0, 1), error =>
        error instanceof RenderRequestError && error.diagnostics[0].code === diagnostic.code);
      const frame = await session.seek(0, 2);
      assert.deepEqual([...frame.rgba], [11,22,33,255]);
      assert.deepEqual(frame.render, {painter:'gpu',fidelity:'preview'});
      assert.deepEqual(frame.diagnostics, [{...diagnostic,recovery:'device_recreated'}]);
    } finally { await session.close(); }
  });
});

test('an invalid scene failure rejects the pending request', {timeout:5000}, async t => {
  await fake("if(op==='open')send({ok:false,error:'scene failed',diagnostics:42});", async path => {
    const spawn = childProcess.spawn;
    const launcher = t.mock.method(childProcess, 'spawn', (executable: string, args: string[], options: SpawnOptions) => {
      assert.deepEqual(args, ['--home-preview']);
      return spawn(executable, [path, ...args], options);
    });
    syncBuiltinESMExports();
    const client = new SceneRenderClient(process.execPath);
    try {
      await assert.rejects(client.openScene('fixture.nothing'), /Invalid Nothing render diagnostics/);
    } finally {
      await client.close();
      launcher.mock.restore();
      syncBuiltinESMExports();
    }
  });
});

test('only a line feed ends a message, however its bytes arrive', async () => {
  const said = ['{"copy":"Two\u2028soft\u2029lines\u0085"}', '{}', '{"copy":"한글"}', '{"cut":"off'];
  const bytes = Buffer.from(said.join('\n'));
  for (const size of [1, 7, bytes.length]) {
    const pieces: Buffer[] = [], read: string[] = [];
    for (let at = 0; at < bytes.length; at += size) pieces.push(bytes.subarray(at, at + size));
    for await (const message of messages(Readable.from(pieces, { objectMode: false }))) read.push(message);
    assert.deepEqual(read, said);
  }
});

test('a soft line break in an answer leaves both clients running', {timeout:5000}, async t => {
  await fake(`
    if (op === 'inspect') send({...doc,snapshot:{...doc.snapshot,name:'Two\\u2028lines'}});
    if (op === 'open') send({ok:false,error:'Two\\u2029lines'});
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await NativeSession.open(process.execPath, path);
    try { assert.equal(session.document.snapshot.name, 'Two\u2028lines'); } finally { await session.close(); }

    const spawn = childProcess.spawn;
    const launcher = t.mock.method(childProcess, 'spawn', (executable: string, args: string[], options: SpawnOptions) =>
      spawn(executable, [path, ...args], options));
    syncBuiltinESMExports();
    const client = new SceneRenderClient(process.execPath);
    try {
      await assert.rejects(client.openScene('fixture.nothing'), { message: 'Two\u2029lines' });
    } finally {
      await client.close();
      launcher.mock.restore();
      syncBuiltinESMExports();
    }
  });
});

test('half a character in a command arrives as a whole one', {timeout:5000}, async t => {
  await fake(`
    if (op === 'inspect') send({...doc,editable:true});
    if (op === 'editor') send({ok:false,error:command.name});
    if (op === 'open') send({ok:false,error:JSON.parse(line).scene});
    if (op === 'close') { send({}); break; }
  `, async path => {
    const half = 'Half \uD83D of \uD83D\uDE00', whole = 'Half \uFFFD of \uD83D\uDE00';
    const session = await openEditor(t, path);
    try {
      await assert.rejects(session.editor({ op: 'renameTimeline', revision: 0, name: half }), { message: whole });
    } finally { await session.close(); }

    const spawn = childProcess.spawn;
    const launcher = t.mock.method(childProcess, 'spawn', (executable: string, args: string[], options: SpawnOptions) =>
      spawn(executable, [path, ...args], options));
    syncBuiltinESMExports();
    const client = new SceneRenderClient(process.execPath);
    try {
      await assert.rejects(client.openScene(half), ({ message }: Error) => message.endsWith(whole));
    } finally {
      await client.close();
      launcher.mock.restore();
      syncBuiltinESMExports();
    }
  });
});

test('a producer must acknowledge strict rendering before the client can open', async t => {
  await fake("if(op==='inspect')send(doc)", async path => {
    const spawn = childProcess.spawn;
    const launcher = t.mock.method(childProcess, 'spawn', (executable: string, args: string[], options: SpawnOptions) => {
      assert.deepEqual(args, ['--strict', 'fixture']);
      return spawn(executable, [path, ...args], options);
    });
    syncBuiltinESMExports();
    try {
      await assert.rejects(NativeSession.open(process.execPath, 'fixture', undefined, {renderPolicy:'strict'}),
        /did not acknowledge strict/);
    } finally {
      launcher.mock.restore();
      syncBuiltinESMExports();
    }
  });
});

test('strict exports require an explicit export capability before sending', async () => {
  for (const inspection of ['doc', "{...doc,renderPolicy:'strict'}"]) {
    await fake(`
      if (op === 'inspect') send(${inspection});
      if (op === 'export') process.exit(17);
      if (op === 'seek') {
        send({revision:0,frame,generation,width:1,height:1,bytes:4});
        writeSync(3,Buffer.from([1,2,3,255]));
      }
      if (op === 'close') { send({}); break; }
    `, async path => {
      const session = await NativeSession.open(process.execPath, path);
      try {
        await assert.rejects(session.startExport('/unused.mp4', 0, 'strict'), /does not support strict/);
        assert.deepEqual([...(await session.seek(0)).rgba], [1,2,3,255]);
      } finally { await session.close(); }
    });
  }
});

test('a strict export acknowledges its policy without changing viewer policy', async () => {
  await fake(`
    if (op === 'inspect') send({...doc,renderPolicy:'bestEffort',supportsStrictRender:true});
    if (op === 'export') {
      const { renderPolicy } = JSON.parse(line);
      if (renderPolicy !== 'strict') throw new Error('expected strict export');
      send({renderPolicy,status:{state:'running',frames:1,rendered:0}});
    }
    if (op === 'seek') {
      send({revision:0,frame,generation,width:1,height:1,bytes:4});
      writeSync(3,Buffer.from([1,2,3,255]));
    }
    if (op === 'close') { send({}); break; }
  `, async path => {
    const session = await NativeSession.open(process.execPath, path);
    try {
      assert.deepEqual(await session.startExport('/unused.mp4', 0, 'strict'), {state:'running',frames:1,rendered:0});
      assert.deepEqual([...(await session.seek(0)).rgba], [1,2,3,255]);
    } finally { await session.close(); }
  });
});
