import assert from 'node:assert/strict';
import childProcess, { type SpawnOptions } from 'node:child_process';
import { mkdtemp, writeFile, rm } from 'node:fs/promises';
import { syncBuiltinESMExports } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test, { type TestContext } from 'node:test';
import { NativeSession, RenderRequestError, SceneRenderClient } from '../src/client/index.ts';
import { spawnWorker } from '../src/client/worker.ts';

test('packaged workers pin media lookup and preserve the Linux desktop session', async t => {
  const linuxSession = {
    HOME: '/home/editor',
    XDG_RUNTIME_DIR: '/run/user/1000',
    PULSE_SERVER: 'unix:/run/user/1000/pulse/native',
    SDL_AUDIODRIVER: 'dummy',
    WAYLAND_DISPLAY: 'wayland-0',
  };
  const runtime = await mkdtemp(join(tmpdir(), 'n4-runtime-'));
  t.after(() => rm(runtime, { recursive: true, force: true }));
  const platform = t.mock.property(process, 'platform', 'darwin');
  t.mock.property(process, 'env', { ...linuxSession, PATH: '/usr/bin', LD_LIBRARY_PATH: '/unrelated' });
  const executable = join(runtime, 'n4-host');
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
  await writeFile(join(runtime, 'n4-runtime.json'), '{}');
  spawnWorker(executable, []);
  platform.mock.restore();
  t.mock.property(process, 'platform', 'linux');
  spawnWorker(executable, []);
  spawnWorker('n4-host', []);

  assert.deepEqual(workerEnvironments, [
    undefined, { PATH: runtime }, { PATH: runtime, ...linuxSession }, undefined,
  ]);
});

// A process fixture exercises the actual control/pixel pipes, including EOF during an image.
async function fake(body: string, run: (script: string) => Promise<void>) {
  const dir = await mkdtemp(join(tmpdir(), 'n4-wire-'));
  try {
    const script = join(dir, 'service.mjs');
    await writeFile(script, `
      import { createInterface } from 'node:readline';
      import { writeSync } from 'node:fs';
      const doc={sessionId:'test',revision:0,size:[1,1],protocol:6,waveforms:{},
        snapshot:{name:'fixture',duration:1,fps:[24,1],placements:[],definitions:{},fontReport:{missingFamilies:[]}}};
      for await (const line of createInterface({ input:process.stdin })) {
        const {op,id,frame,generation,command,gesture,after,measure,revision,sequence}=JSON.parse(line);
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
      await assert.rejects(session.audioLevels(), /Invalid N4 audio levels/);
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

test('a typed render failure consumes no picture and the next frame retains diagnostics', async () => {
  const diagnostic = { code: 'gpuArtFailure', phase: 'render', message: 'GPU artwork failed' };
  await fake(`
    const diagnostic = ${JSON.stringify(diagnostic)};
    if (op === 'inspect') send(doc);
    if (op === 'seek' && generation === 1) send({ok:false,error:diagnostic.message,diagnostics:[diagnostic],bytes:0});
    if (op === 'seek' && generation === 2) {
      send({revision:0,frame,generation,width:1,height:1,bytes:4,
        render:{painter:'cpu',fidelity:'preview'},diagnostics:[{...diagnostic,recovery:'cpuArtwork'}]});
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
      assert.deepEqual(frame.render, {painter:'cpu',fidelity:'preview'});
      assert.deepEqual(frame.diagnostics, [{...diagnostic,recovery:'cpuArtwork'}]);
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
      await assert.rejects(client.openScene('fixture.nothing'), /Invalid N4 render diagnostics/);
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
