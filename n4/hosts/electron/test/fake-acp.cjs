#!/usr/bin/env node
// A local ACP v1 agent for electron-assistant.cjs. It never calls a provider or modifies the film.
const { createHash, randomUUID } = require('node:crypto');
const { appendFileSync, existsSync, readFileSync, realpathSync, rmSync, writeFileSync } = require('node:fs');
const { basename, dirname, join } = require('node:path');
const { createInterface } = require('node:readline');

const agent = basename(process.argv[1], '.cjs');
const isCodex = agent === 'codex-acp';
const directory = dirname(process.argv[1]);
const log = join(directory, 'requests.jsonl');
const sessionFile = id => join(directory, createHash('sha256').update(id).digest('hex') + '.session.json');
const reply = (id, result) => send({ id, result });
const send = body => process.stdout.write(JSON.stringify({ jsonrpc: '2.0', ...body }) + '\n');
const sessionUpdate = update => send({ method: 'session/update', params: { sessionId, update } });
const update = update => {
  history.push(update);
  saveSession();
  sessionUpdate(update);
};
const text = text => update({ sessionUpdate: 'agent_message_chunk', content: { type: 'text', text } });
const recordPrompt = prompt => {
  const messageId = randomUUID();
  for (const content of prompt) history.push({ sessionUpdate: 'user_message_chunk', messageId, content });
  saveSession();
};
const mode = {
  id: 'mode', name: 'Mode', category: 'mode', type: 'select',
  currentValue: isCodex ? 'workspace-write' : 'default',
  options: isCodex ? [{
    group: 'sandbox', name: 'Sandbox modes', options: [
      { value: 'workspace-write', name: 'Workspace write' },
      { value: 'agent', name: 'Auto review' },
      { value: 'agent-full-access', name: 'Full access' },
    ],
  }] : [
    { value: 'default', name: 'Manual' },
    { value: 'acceptEdits', name: 'Accept edits' },
    { value: 'auto', name: 'Auto' },
  ],
};
const model = {
  id: 'model', name: 'Model', category: 'model', type: 'select',
  currentValue: 'default-model',
  options: [
    { value: 'fast-model', name: 'Fast test model' },
    { value: 'default-model', name: 'Default test model' },
  ],
};
const configOptions = isCodex ? [mode, model] : [mode];
let sessionId;
let history = [];
let pendingTurn;
let loaded = false;

function saveSession() {
  writeFileSync(sessionFile(sessionId), JSON.stringify({ cwd: process.cwd(), history, mode: mode.currentValue, model: model.currentValue }));
}

function missing(id, requestedID) {
  send({ id, error: { code: -32002, message: 'Resource not found', data: { sessionId: requestedID } } });
}

createInterface({ input: process.stdin }).on('line', line => {
  const { method, id, params, result } = JSON.parse(line);
  appendFileSync(log, JSON.stringify({ agent, cwd: process.cwd(), method, id, params, result }) + '\n');

  switch (method) {
    case 'initialize':
      reply(id, { protocolVersion: 1, agentCapabilities: isCodex ? {
        loadSession: true,
        sessionCapabilities: { delete: {} },
        promptCapabilities: { embeddedContext: true, image: true },
      } : {}, authMethods: [], ...(isCodex && { _meta: { steering: { supported: true } } }) });
      break;
    case 'session/new': {
      sessionId = `${agent}-test-session-${randomUUID()}`;
      history = [];
      saveSession();
      const barrier = join(directory, 'pause-new-session');
      if (existsSync(barrier)) {
        const wait = setInterval(() => {
          if (existsSync(barrier)) return;
          clearInterval(wait);
          reply(id, { sessionId, configOptions });
        }, 20);
        wait.unref();
      } else {
        reply(id, { sessionId, configOptions });
      }
      break;
    }
    case 'session/load': {
      if (params.sessionId === 'temporary-session-id') {
        send({ id, error: { code: -32603, message: 'Temporary agent failure' } });
        break;
      }
      let saved;
      try {
        saved = JSON.parse(readFileSync(sessionFile(params.sessionId), 'utf8'));
      } catch (error) {
        if (error.code !== 'ENOENT') throw error;
        missing(id, params.sessionId);
        break;
      }
      if (saved.cwd !== realpathSync(params.cwd)) {
        missing(id, params.sessionId);
        break;
      }
      sessionId = params.sessionId;
      history = saved.history;
      loaded = true;
      mode.currentValue = saved.mode;
      model.currentValue = saved.model;
      for (const update of history) {
        const link = update.content;
        if (update.sessionUpdate === 'user_message_chunk' && link.type === 'resource_link' && link.uri.endsWith('/')) {
          sessionUpdate({ ...update, content: { type: 'text', text: `[@${link.name}](${link.uri})` } });
        } else {
          sessionUpdate(update);
        }
      }
      sessionUpdate({ sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: '\nReplayed from the fake agent.' } });
      reply(id, { configOptions });
      break;
    }
    case 'session/delete':
      try {
        rmSync(sessionFile(params.sessionId));
      } catch (error) {
        if (error.code !== 'ENOENT') throw error;
        missing(id, params.sessionId);
        break;
      }
      reply(id, {});
      break;
    case 'session/set_config_option':
      configOptions.find(option => option.id === params.configId).currentValue = params.value;
      saveSession();
      reply(id, { configOptions });
      break;
    case 'session/prompt': {
      recordPrompt(params.prompt);
      if (params.prompt[0].text === 'Wait for cancellation.') {
        pendingTurn = id;
        text('Waiting for Stop.');
        update({ sessionUpdate: 'agent_thought_chunk', content: { type: 'text', text: 'Checking what to read next.' } });
      } else if (params.prompt[0].text === 'Keep this turn running for the queue test.') {
        pendingTurn = id;
        text('The queue test turn is running.');
      } else if (params.prompt.some(part => part.type === 'resource_link')) {
        text(loaded ? 'Resumed Codex response.' : 'Received external references.');
        reply(id, { stopReason: 'end_turn' });
      } else if (params.prompt.length > 1) {
        text('Received editor context.');
        reply(id, { stopReason: 'end_turn' });
      } else if (loaded) {
        text('Resumed Codex response.');
        reply(id, { stopReason: 'end_turn' });
      } else if (isCodex && params.prompt[0].text === 'What is in this project?') {
        pendingTurn = id;
        text('Before ');
        text('permission.');
        update({ sessionUpdate: 'tool_call', toolCallId: 'read', title: 'Read a file outside the film', kind: 'read', status: 'pending' });
        update({ sessionUpdate: 'tool_call', toolCallId: 'search', title: 'List film files', kind: 'search', status: 'completed' });
        send({ method: 'session/request_permission', id: 'test-permission', params: {
          sessionId, toolCall: { toolCallId: 'read', title: 'Read a file outside the film' },
          options: [
            { optionId: 'allow', name: 'Allow once', kind: 'allow_once' },
            { optionId: 'reject', name: 'Reject once', kind: 'reject_once' },
          ],
        } });
      } else {
        text(isCodex ? 'New Codex response.' : 'Claude Code response.');
        reply(id, { stopReason: 'end_turn' });
      }
      break;
    }
    case '_session/steering':
      if (pendingTurn === undefined) {
        reply(id, { outcome: 'promptRequired', reason: 'noRunningTurn' });
      } else if (params.prompt[0].text === 'Send when a steer misses.') {
        const finished = pendingTurn;
        pendingTurn = undefined;
        reply(finished, { stopReason: 'end_turn' });
        // The turn's response can reach the host before the steer outcome.
        setTimeout(() => reply(id, { outcome: 'promptRequired', reason: 'noRunningTurn' }), 75);
      } else {
        // The Codex v1 adapter records a steer without a live user-message echo.
        recordPrompt(params.prompt);
        reply(id, { outcome: 'injected' });
        text('The active reply continued after steering.');
      }
      break;
    case 'session/cancel':
      reply(pendingTurn, { stopReason: 'cancelled' });
      pendingTurn = undefined;
      break;
    default:
      if (id === 'test-permission' && pendingTurn !== undefined) {
        update({ sessionUpdate: 'tool_call_update', toolCallId: 'read', status: 'completed' });
        text('Permission received.');
        reply(pendingTurn, { stopReason: 'end_turn' });
        pendingTurn = undefined;
      } else if (method && id !== undefined) {
        send({ id, error: { code: -32601, message: `Unknown method ${method}` } });
      }
  }
});
