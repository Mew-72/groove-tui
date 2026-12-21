/**
 * What the mini player UI talks to. Two implementations:
 *  - local:  same JS realm as the main window (Document Picture-in-Picture). Reads the stores.
 *  - remote: a separate window (Tauri webview window or popup). Talks over the transport.
 */
import { player } from '../stores/player.svelte';
import { ui } from '../stores/ui.svelte';
import { CLOSE_GRACE_MS, epochNow, type MiniCommand, type MiniPalette, type MiniSnapshot } from './protocol';
import { createTransport } from './transport';

/**
 * Where snapshots read the main window's poster palette from. The host sets it (main window
 * only), so the mini window never loads the palette store or extracts colours itself.
 * Reading it inside `watchPlayer` makes a palette change push a snapshot.
 */
let paletteSource: (() => MiniPalette) | null = null;
export function setMiniPaletteSource(source: (() => MiniPalette) | null): void {
  paletteSource = source;
}

export interface MiniModel {
  /** Latest state; null until the main window answers. */
  readonly snapshot: MiniSnapshot | null;
  /** False if the main window went away. */
  readonly connected: boolean;
  send(command: MiniCommand): void;
  /** Bring the full app back to the front. */
  expand(): void;
  close(): void;
  dispose(): void;
}

export function snapshotNow(): MiniSnapshot {
  return {
    status: player.status,
    track: player.track ? $state.snapshot(player.track) : null,
    message: player.message,
    durationSecs: player.duration,
    positionSecs: player.positionNow(),
    sampledAt: epochNow(),
    queue: $state.snapshot(player.queue),
    canGoBack: player.track !== null,
    volume: player.volume,
    muted: player.muted,
    repeat: player.repeat,
    theme: ui.theme,
    reducedMotion: ui.reducedMotion,
    ...(paletteSource ? { palette: paletteSource() } : {}),
  };
}

/** Runs once per state change or position jump. Returns a stop function. */
export function watchPlayer(onChange: () => void): () => void {
  return $effect.root(() => {
    $effect(() => {
      void player.syncVersion;
      void player.status;
      void player.track;
      // The array is replaced on every edit (shuffle/reorder keep the length), so track it.
      void player.queue;
      void player.queue.length;
      void player.volume;
      void player.muted;
      void player.duration;
      void player.repeat;
      void ui.theme;
      void ui.reducedMotion;
      void paletteSource?.();
      onChange();
    });
  });
}

export function runCommand(command: MiniCommand): void {
  switch (command.name) {
    case 'toggle':
      void player.togglePlay();
      break;
    case 'next':
      void player.next();
      break;
    case 'previous':
      void player.previous();
      break;
    case 'seek':
      void player.seek(command.secs);
      break;
    case 'volume':
      void player.setVolume(command.value);
      break;
    case 'mute':
      void player.toggleMute();
      break;
    case 'repeat':
      void player.cycleRepeat();
      break;
    case 'shuffle':
      void player.shuffleQueue();
      break;
    case 'theme':
      ui.toggleTheme();
      break;
  }
}

class LocalModel implements MiniModel {
  snapshot = $state<MiniSnapshot | null>(snapshotNow());
  readonly connected = true;
  private stop: () => void;
  private heartbeat: ReturnType<typeof setInterval>;

  constructor(private hooks: { expand: () => void; close: () => void }) {
    this.stop = watchPlayer(() => (this.snapshot = snapshotNow()));
    // Main-window timers keep running when it is hidden; the mini UI interpolates in between.
    this.heartbeat = setInterval(() => {
      if (player.status === 'playing') this.snapshot = snapshotNow();
    }, 1000);
  }

  send(command: MiniCommand) {
    runCommand(command);
  }
  expand() {
    this.hooks.expand();
  }
  close() {
    this.hooks.close();
  }
  dispose() {
    this.stop();
    clearInterval(this.heartbeat);
  }
}

export function createLocalModel(hooks: { expand: () => void; close: () => void }): MiniModel {
  return new LocalModel(hooks);
}

function isTauri(): boolean {
  return '__TAURI_INTERNALS__' in window;
}

async function closeOwnWindow() {
  if (isTauri()) {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    await getCurrentWindow().close();
  } else {
    window.close();
  }
}

class RemoteModel implements MiniModel {
  snapshot = $state<MiniSnapshot | null>(null);
  connected = $state(true);
  private transport = createTransport('mini');
  private off: () => void;
  private watchdog: ReturnType<typeof setInterval>;
  private lastHeard = Date.now();
  private closeTimer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    this.off = this.transport.onMessage((m) => {
      this.lastHeard = Date.now();
      if (m.type === 'close') {
        // Main window closing or reloading: close unless it comes back.
        this.connected = false;
        clearTimeout(this.closeTimer);
        this.closeTimer = setTimeout(() => void closeOwnWindow(), CLOSE_GRACE_MS);
        return;
      }
      clearTimeout(this.closeTimer);
      this.connected = true;
      if (m.type === 'snapshot') this.snapshot = m.snapshot;
      else if (m.type === 'ready') this.transport.post({ type: 'hello' });
    });
    this.transport.post({ type: 'hello' });
    // If the main window was reloaded or is slow to answer, keep asking.
    this.watchdog = setInterval(() => {
      const playing = this.snapshot?.status === 'playing';
      if (!this.snapshot || (playing && Date.now() - this.lastHeard > 3000)) {
        this.connected = this.snapshot !== null && Date.now() - this.lastHeard < 6000;
        this.transport.post({ type: 'hello' });
      }
    }, 1500);
    window.addEventListener('pagehide', () => this.transport.post({ type: 'bye' }));
  }

  send(command: MiniCommand) {
    this.transport.post({ type: 'command', command });
  }
  expand() {
    this.transport.post({ type: 'expand' });
  }
  close() {
    this.transport.post({ type: 'bye' });
    void closeOwnWindow();
  }
  dispose() {
    this.off();
    clearInterval(this.watchdog);
    clearTimeout(this.closeTimer);
    this.transport.close();
  }
}

export function createRemoteModel(): MiniModel {
  return new RemoteModel();
}
