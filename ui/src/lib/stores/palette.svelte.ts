/**
 * The current song's poster palette. Follows `player.track.cover_url` and `ui.theme`.
 *
 *   <div class="paper" style={artPalette.style}>...</div>
 *
 * `.style` is an inline-style string of `--art-paper/--art-ink/--art-accent/--art-accent2/--art-glow`.
 * Components fade between songs with a CSS `transition` on the properties that use the vars
 * (the `.paper` class in styles/hero.css already does).
 */
import { defaultPalette, extractPalette, paletteStyle, paletteToVars, type Palette } from '../palette';
import { player } from './player.svelte';
import { ui } from './ui.svelte';

class ArtPaletteStore {
  palette = $state<Palette>(defaultPalette(ui.theme));
  style = $derived(paletteStyle(this.palette));
  vars = $derived(paletteToVars(this.palette));
  /** The cover URL the current palette was extracted from (null = default palette). */
  source = $state<string | null>(null);
  /** The cover the palette should follow (null = default palette). */
  url = $derived(ui.coverColors ? (player.track?.cover_url ?? null) : null);
  /** True once the palette matches `url` (or there is nothing to extract). */
  settled = $derived(this.url === null || this.source === this.url);

  private token = 0;

  constructor() {
    // Module-level singleton: an effect root that lives for the app's lifetime.
    $effect.root(() => {
      $effect(() => {
        // Settings > Appearance > "Colours from cover art" off: always the default palette.
        // `this.url` is a string derived: player.track is a new object on every state event,
        // and re-running for the same cover would only invalidate an in-flight extraction.
        const url = this.url;
        const theme = ui.theme;
        const token = ++this.token;
        if (!url) {
          this.palette = defaultPalette(theme);
          this.source = null;
          return;
        }
        void extractPalette(url, theme).then((p) => {
          if (token !== this.token) return; // a newer track/theme won
          this.palette = p;
          this.source = url;
        });
      });
    });
  }
}

export const artPalette = new ArtPaletteStore();
