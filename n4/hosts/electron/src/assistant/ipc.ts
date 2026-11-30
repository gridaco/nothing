import type { WebContents } from 'electron';
import { AssistantSession, availableAgents } from './session.ts';
import { isAssistantAgent, type AssistantAgent, type AssistantRequest, type AssistantUpdate } from './types.ts';

interface Connection {
  agent: AssistantAgent;
  session: AssistantSession;
  started: Promise<void>;
  ready: boolean;
}

export function bindAssistant(contents: WebContents, rendererURL: string, directory: string, preference: {
  preferredAgent(): AssistantAgent;
  chooseAgent(agent: AssistantAgent): void;
}) {
  let current: Connection | undefined;
  let closed = false;
  let documentGeneration = 0;

  function reset() {
    const old = current;
    current = undefined;
    old?.session.dispose();
  }

  function send(update: AssistantUpdate) {
    if (!closed && !contents.isDestroyed() && contents.mainFrame.url === rendererURL)
      contents.send('n4.assistant.event', update);
  }

  function resetDocument() {
    documentGeneration += 1;
    reset();
  }

  contents.on('did-navigate', resetDocument);
  contents.on('render-process-gone', resetDocument);
  contents.once('destroyed', resetDocument);

  contents.ipc.handle('n4.assistant.request', async (event, request: AssistantRequest) => {
    if (closed || !event.senderFrame || event.senderFrame !== contents.mainFrame ||
        event.senderFrame.url !== rendererURL) throw new Error('Unknown assistant launcher');

    switch (request?.type) {
      case 'available': return { agents: availableAgents(), preferredAgent: preference.preferredAgent() };
      case 'chooseAgent':
        if (!isAssistantAgent(request.agent)) throw new Error('Unknown assistant');
        preference.chooseAgent(request.agent);
        if (current?.agent !== request.agent) reset();
        return;
      case 'start': {
        const agent = request.agent;
        if (!isAssistantAgent(agent)) throw new Error('Unknown assistant');
        if (current?.agent === agent) return current.started;
        reset();
        const session = new AssistantSession(directory, update => {
          if (current?.session !== session) return;
          if (update.type === 'disconnected') reset();
          send(update);
        });
        const connection: Connection = {
          agent, session, ready: false,
          started: session.start(agent).then(() => {
            if (current !== connection) throw new Error('Assistant connection closed');
            connection.ready = true;
          }).catch(error => {
            if (current === connection) reset();
            throw error;
          }),
        };
        current = connection;
        return connection.started;
      }
      case 'prompt': {
        if (typeof request.text !== 'string' || !request.text.trim()) throw new Error('Enter a message');
        if (!Number.isSafeInteger(request.turnId)) throw new Error('Invalid assistant turn');
        if (!current?.ready) throw new Error('Assistant is disconnected');
        preference.chooseAgent(current.agent);
        const { turnId } = request;
        const generation = documentGeneration;
        let failure: string | undefined;
        // Complete on the update channel so the invoke reply cannot overtake the final chunks.
        try {
          await current.session.prompt(request.text);
        } catch (error) {
          failure = error instanceof Error ? error.message : String(error);
        }
        if (generation === documentGeneration) send({ type: 'turnFinished', turnId, error: failure });
        return;
      }
      case 'model':
        if (typeof request.id !== 'string' || !request.id) throw new Error('Choose a model.');
        if (!current?.ready) throw new Error('Assistant is disconnected');
        return current.session.setModel(request.id);
      case 'permission':
        if (typeof request.requestId !== 'string' || typeof request.optionId !== 'string')
          throw new Error('Invalid permission response');
        if (!current?.ready) throw new Error('Assistant is disconnected');
        return current.session.respondToPermission(request.requestId, request.optionId);
      case 'cancel':
        if (current?.ready) return current.session.cancel();
        reset();
        return;
      default:
        throw new Error('Unknown assistant request');
    }
  });

  return () => { closed = true; reset(); };
}
