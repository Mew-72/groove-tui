/**
 * Main-window side of the mini player.
 *
 * Opening strategy, best first:
 *  1. Tauri: a separate frameless, always-on-top webview window (label "mini") loading
 *     `index.html?view=mini`. Needs these capabilities on the Rust side (windows "main", "mini"):
 *       core:default, core:webview:allow-create-webview-window, core:window:allow-close,
 *       core:window:allow-set-focus, core:window:allow-unminimize, core:window:allow-show,
 *       core:window:allow-start-dragging
 *  2. Browser with Document Picture-in-Picture (Chromium 116+): an always-on-top window the
 *     main window renders into directly.
 *  3. Plain popup (`window.open`), not always on top.
 *
 * In every case the main window stays the source of truth and the mini player is a remote
 * view fed by snapshots (see protocol.ts).
 */
import { mount, unmount } from 'svelte';
import { artPalette } from '../stores/palette.svelte';
import { player } from '../stores/player.svelte';
import { ui } from '../stores/ui.svelte';
import { MINI_QUERY, type MiniPalette, type MiniToMain } from './protocol';
import { createTransport, type Transport } from './transport';
import {
  createLocalModel,
  runCommand,
  setMiniPaletteSource,
  snapshotNow,
  watchPlayer,
  type MiniModel,
} from './model.svelte';

/** A plain (cloneable) copy of the live poster palette, read reactively. */
function currentPalette(): MiniPalette {
  const p = artPalette.palette;
  return { paper: p.paper, ink: p.ink, accent: p.accent, accent2: p.accent2, glow: p.glow };
}

export type MiniKind = 'tauri' | 'pip' | 'popup';

export const MINI_SIZE = { width: 460, height: 210 } as const;
const TAURI_LABEL = 'mini';
const HEARTBEAT_MS = 1000;

interface DocumentPiP {
  requestWindow(options: { width: number; height: number; disallowReturnToOpener?: boolean }): Promise<Window>;
  window: Window | null;
}

function documentPiP(): DocumentPiP | null {
  const api = (window as Window & { documentPictureInPicture?: DocumentPiP }).documentPictureInPicture;
  return api && typeof api.requestWindow === 'function' ? api : null;
}

function isTauri(): boolean {
  return '__TAURI_INTERNALS__' in window;
}

/** Copies the main document's styles (tokens, fonts, component CSS) into another document. */
function cloneStyles(target: Document) {
  for (const node of document.head.querySelectorAll('style, link[rel="stylesheet"]')) {
    if (node instanceof HTMLLinkElement) {
      const link = target.createElement('link');
      link.rel = 'stylesheet';
      link.href = node.href; // absolute, so it resolves inside about:blank
      target.head.append(link);
    } else {
      const style = target.createElement('style');
      style.textContent = node.textContent;
      target.head.append(style);
    }
  }
}

class MiniHost {
  open = $state(false);
  kind = $state<MiniKind | null>(null);

  private transport: Transport<'main'> | null = null;
  private stopSync: (() => void) | null = null;
  private popup: Window | null = null;
  private pip: { win: Window; app: Record<string, unknown> } | null = null;

  /** Start listening for a mini window (also one that survived a main-window reload). */
  init(): () => void {
    this.transport = createTransport('main');
    // Snapshots carry the poster colours so the mini window paints on the same paper.
    setMiniPaletteSource(currentPalette);
    const off = this.transport.onMessage((m) => this.onMessage(m));
    // Tell any mini window that survived a reload to say hello again.
    this.transport.post({ type: 'ready' });
    const onUnload = () => this.transport?.post({ type: 'close' });
    window.addEventListener('pagehide', onUnload);
    return () => {
      off();
      setMiniPaletteSource(null);
      window.removeEventListener('pagehide', onUnload);
      this.stopSyncLoop();
      this.transport?.close();
      this.transport = null;
    };
  }

  async toggle(): Promise<void> {
    if (this.open) await this.close();
    else await this.show();
  }

  async show(): Promise<void> {
    if (this.open) return this.focusMini();
    if (isTauri()) {
      await this.openTauri();
    } else if (documentPiP()) {
      await this.openPiP();
    } else {
      this.openPopup();
    }
    ui.announce('Mini player opened');
  }

  async close(): Promise<void> {
    if (this.pip) {
      this.pip.win.close();
    } else {
      // Remote windows close themselves on this message.
      this.transport?.post({ type: 'close' });
      this.popup?.close();
    }
    this.markClosed();
  }

  // ---- strategies ---------------------------------------------------------------------

  private async openTauri() {
    const { WebviewWindow } = await import('@tauri-apps/api/webviewWindow');
    const existing = await WebviewWindow.getByLabel(TAURI_LABEL);
    if (existing) {
      await existing.setFocus();
      return;
    }
    const win = new WebviewWindow(TAURI_LABEL, {
      url: `index.html?view=${MINI_QUERY}`,
      title: 'Groove mini player',
      width: MINI_SIZE.width,
      height: MINI_SIZE.height,
      minWidth: 260,
      minHeight: 96,
      alwaysOnTop: true,
      decorations: false,
      resizable: true,
      shadow: true,
      focus: true,
    });
    void win.once('tauri://error', () => this.markClosed());
    void win.once('tauri://destroyed', () => this.markClosed());
    this.markOpen('tauri');
  }

  private async openPiP() {
    const api = documentPiP()!;
    // requestWindow needs the click's user activation, so ask for the window first.
    const win = await api.requestWindow({ ...MINI_SIZE });
    // Load the component before copying styles: importing it injects its CSS into this document.
    const { default: MiniPlayer } = await import('../../mini/MiniPlayer.svelte');
    win.document.title = 'Groove mini player';
    cloneStyles(win.document);
    win.document.documentElement.dataset.theme = ui.theme;
    win.document.documentElement.dataset.motion = ui.reducedMotion ? 'reduced' : 'full';
    win.document.documentElement.lang = 'en';

    const model: MiniModel = createLocalModel({
      expand: () => {
        window.focus();
        win.close();
      },
      close: () => win.close(),
    });
    const app = mount(MiniPlayer, { target: win.document.body, props: { model, win } });
    this.pip = { win, app };
    win.addEventListener('pagehide', () => {
      void unmount(app);
      model.dispose();
      this.pip = null;
      this.markClosed();
    });
    this.markOpen('pip');
  }

  private openPopup() {
    const url = new URL(location.href);
    url.search = `?view=${MINI_QUERY}`;
    url.hash = '';
    const features = `popup,width=${MINI_SIZE.width},height=${MINI_SIZE.height}`;
    this.popup = window.open(url.toString(), 'groove-mini', features);
    if (this.popup) this.markOpen('popup');
  }

  private async focusMini() {
    if (this.pip) this.pip.win.focus();
    else if (this.popup && !this.popup.closed) this.popup.focus();
    else if (this.kind === 'tauri') {
      const { WebviewWindow } = await import('@tauri-apps/api/webviewWindow');
      await (await WebviewWindow.getByLabel(TAURI_LABEL))?.setFocus();
    }
  }

  // ---- remote sync --------------------------------------------------------------------

  private markOpen(kind: MiniKind) {
    this.open = true;
    this.kind = kind;
    if (kind !== 'pip') this.startSyncLoop();
  }

  private markClosed() {
    this.open = false;
    this.kind = null;
    this.popup = null;
    this.stopSyncLoop();
  }

  private onMessage(m: MiniToMain) {
    switch (m.type) {
      case 'hello':
        // A remote mini window loaded (or reloaded): adopt it and send the full state.
        if (!this.open) this.markOpen(isTauri() ? 'tauri' : 'popup');
        this.transport?.post({ type: 'snapshot', snapshot: snapshotNow() });
        break;
      case 'command':
        runCommand(m.command);
        break;
      case 'expand':
        void this.focusMain();
        break;
      case 'bye':
        // A popup may not be allowed to close itself; the opener can.
        if (this.popup && !this.popup.closed) this.popup.close();
        this.markClosed();
        break;
    }
  }

  private async focusMain() {
    if (isTauri()) {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      const win = getCurrentWindow();
      await win.unminimize();
      await win.show();
      await win.setFocus();
    } else {
      window.focus();
    }
  }

  private startSyncLoop() {
    if (this.stopSync) return;
    const send = () => this.transport?.post({ type: 'snapshot', snapshot: snapshotNow() });
    // Push on every state change / position jump, plus a heartbeat to correct drift.
    const stopEffect = watchPlayer(send);
    const heartbeat = setInterval(() => {
      if (player.status === 'playing') send();
    }, HEARTBEAT_MS);
    this.stopSync = () => {
      stopEffect();
      clearInterval(heartbeat);
    };
  }

  private stopSyncLoop() {
    this.stopSync?.();
    this.stopSync = null;
  }
}

export const miniHost = new MiniHost();
