#!/usr/bin/env node
// A local ACP v1 agent for electron-assistant.cjs. It never calls a provider or modifies the film.
const { appendFileSync } = require('node:fs');
const { basename, dirname, join } = require('node:path');
const { createInterface } = require('node:readline');

const agent = basename(process.argv[1], '.cjs');
const isCodex = agent === 'codex-acp';
const sessionId = `${agent}-test-session`;
const log = join(dirname(process.argv[1]), 'requests.jsonl');
const reply = (id, result) => send({ id, result });
const send = body => process.stdout.write(JSON.stringify({ jsonrpc: '2.0', ...body }) + '\n');
const update = update => send({ method: 'session/update', params: { sessionId, update } });
const text = text => update({ sessionUpdate: 'agent_message_chunk', content: { type: 'text', text } });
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
let pendingTurn;

createInterface({ input: process.stdin }).on('line', line => {
  const { method, id, params, result } = JSON.parse(line);
  appendFileSync(log, JSON.stringify({ agent, cwd: process.cwd(), method, id, params, result }) + '\n');

  switch (method) {
    case 'initialize':
      reply(id, { protocolVersion: 1, agentCapabilities: {}, authMethods: [] });
      break;
    case 'session/new':
      reply(id, { sessionId, configOptions });
      break;
    case 'session/set_config_option':
      configOptions.find(option => option.id === params.configId).currentValue = params.value;
      reply(id, { configOptions });
      break;
    case 'session/prompt':
      if (params.prompt[0].text === 'Wait for cancellation.') {
        pendingTurn = id;
        text('Waiting for Stop.');
        update({ sessionUpdate: 'agent_thought_chunk', content: { type: 'text', text: 'Checking what to read next.' } });
      } else if (isCodex) {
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
        text('Claude Code response.');
        reply(id, { stopReason: 'end_turn' });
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
