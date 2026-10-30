/**
 * Message pipe between the main window and the mini player.
 *  - Tauri: app events (delivered to every webview window of the app).
 *  - Browser (dev, popup, Picture-in-Picture): a same-origin BroadcastChannel.
 */
import { MINI_CHANNEL, type MainToMini, type MiniToMain } from './protocol';

type Side = 'main' | 'mini';
type Inbound<S extends Side> = S extends 'main' ? MiniToMain : MainToMini;
type Outbound<S extends Side> = S extends 'main' ? MainToMini : MiniToMain;

export interface Transport<S extends Side> {
  post(message: Outbound<S>): void;
  onMessage(handler: (message: Inbound<S>) => void): () => void;
  close(): void;
}

const EVENT_TO_MAIN = 'groove-mini://to-main';
const EVENT_TO_MINI = 'groove-mini://to-mini';

function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

function broadcastTransport<S extends Side>(side: S): Transport<S> {
  const channel = new BroadcastChannel(MINI_CHANNEL);
  const handlers = new Set<(m: Inbound<S>) => void>();
  channel.onmessage = (e: MessageEvent<{ to: Side; message: Inbound<S> }>) => {
    if (e.data?.to !== side) return;
    for (const h of handlers) h(e.data.message);
  };
  const to: Side = side === 'main' ? 'mini' : 'main';
  return {
    post: (message) => channel.postMessage({ to, message }),
    onMessage(handler) {
      handlers.add(handler);
      return () => handlers.delete(handler);
    },
    close: () => channel.close(),
  };
}

function tauriTransport<S extends Side>(side: S): Transport<S> {
  const inbound = side === 'main' ? EVENT_TO_MAIN : EVENT_TO_MINI;
  const outbound = side === 'main' ? EVENT_TO_MINI : EVENT_TO_MAIN;
  const api = import('@tauri-apps/api/event');
  const unlisteners: Array<Promise<() => void>> = [];
  return {
    post(message) {
      void api.then((m) => m.emit(outbound, message));
    },
    onMessage(handler) {
      const off = api.then((m) => m.listen<Inbound<S>>(inbound, (e) => handler(e.payload)));
      unlisteners.push(off);
      return () => void off.then((f) => f());
    },
    close() {
      for (const off of unlisteners) void off.then((f) => f());
    },
  };
}

export function createTransport<S extends Side>(side: S): Transport<S> {
  return isTauri() ? tauriTransport(side) : broadcastTransport(side);
}
