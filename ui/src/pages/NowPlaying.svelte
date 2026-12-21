<script module lang="ts">
  // The hero entrance plays once per app load, never on later visits to the page.
  let entered = false;
</script>

<script lang="ts">
  import { player } from '../lib/stores/player.svelte';
  import { lyricsStore } from '../lib/stores/lyrics.svelte';
  import { ui } from '../lib/stores/ui.svelte';
  import { artPalette } from '../lib/stores/palette.svelte';
  import { parallax } from '../lib/parallax';
  import { cleanTitle } from '../lib/format';
  import { EMPTY_TITLE } from '../lib/player-ui';
  import Icon from '../components/Icon.svelte';
  import LyricsPanel from '../components/now/LyricsPanel.svelte';
  import DeckSegmented from '../components/now/DeckSegmented.svelte';
  import TrackFeature from '../components/now/TrackFeature.svelte';
  import UpNext from '../components/now/UpNext.svelte';
  import GiantTitle from '../components/now/GiantTitle.svelte';
  import NowScene from '../components/now/NowScene.svelte';
  import PlayerCard from '../components/player/PlayerCard.svelte';
  import LikeButton from '../components/library/LikeButton.svelte';
  import AddToPlaylistPopover from '../components/library/AddToPlaylistPopover.svelte';

  // Fetch lyrics for the current track while the panel is open.
  $effect(() => {
    if (lyricsStore.open) void lyricsStore.load(player.track);
  });

  const enter = !entered && !ui.reducedMotion;
  entered = true;

  const track = $derived(player.track);
  const giant = $derived(track ? cleanTitle(track.title) : 'Groove 33');
  const no = $derived(String(player.history.length + (track ? 1 : 0)).padStart(2, '0'));
  const footTitle = $derived(track ? `${cleanTitle(track.title)} — ${track.artists || 'Unknown artist'}` : EMPTY_TITLE);
  const year = new Date().getFullYear();

  // ---- lyrics: in the deck, or as a full-page layer (local state; Esc or the button returns) --
  let full = $state(false);
  let cw = $state(0);
  let ch = $state(0);
  // Same thresholds as the container queries below (the page box is the query container).
  const stacked = $derived(cw > 0 && (cw < 840 || cw / Math.max(1, ch) < 1.2));
  const short = $derived(ch > 0 && ch < 640);
  /** A short stacked window has no room for lyrics beside the turntable: go straight to the layer. */
  const forced = $derived(stacked && short && lyricsStore.open);
  const corner = $derived(lyricsStore.open && (full || forced));

  $effect(() => {
    if (!lyricsStore.open) full = false;
  });
  $effect(() => {
    if (!full) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented) return;
      e.preventDefault();
      full = false;
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });
</script>

<!--
  REDESIGN: ONE fused composition, no separate boxed columns. IRIS + Blue Flax + Gentle Breeze + WHITE fusion.
  Layers (back to front):
    blurred color discs (data-depth 0.3-0.5) - from --art-accent/--art-accent2
    giant title (data-depth -0.15..0.1) - overlaps turntable edge, behind/through vinyl
    turntable scene (data-depth -0.2) - hero centred-left
    hairline notes (data-depth 0.4) - tiny live annotations
    deck type - title, actions, tabs floating as typography
    transport pill - slim glass pill floating on page
  
  No separate columns, no bordered card, no hard frames. Title overlaps turntable with mix-blend-mode.
  All sizes from container units (cqw/cqh) with caps. Never scrolls.
-->
<div class="now" style={artPalette.style} use:parallax={{ strength: 22 }}>
  <div class="clip">
    <div class="paper grain" aria-hidden="true"></div>
    <h1 class="sr-only">Now playing</h1>

    <div
      class="area"
      class:lyrics-on={lyricsStore.open}
      class:corner
      class:enter
      bind:clientWidth={cw}
      bind:clientHeight={ch}
    >
      <div class="stage">
        <!-- Gentle Breeze color discs behind everything -->
        <div class="discs" aria-hidden="true">
          <div class="disc large" data-depth="0.5" style:background={artPalette.vars['--art-accent']}></div>
          <div class="disc medium" data-depth="0.4" style:background={artPalette.vars['--art-accent2']}></div>
          <div class="disc small" data-depth="0.3" style:background={`color-mix(in oklab, ${artPalette.vars['--art-accent']} 70%, ${artPalette.vars['--art-accent2']})`}></div>
        </div>

        <!-- IRIS giant title overlapping turntable -->
        <div class="giant-cell" data-depth="0.05" aria-hidden="true"><GiantTitle text={giant} {enter} /></div>
        
        <!-- Turntable hero centred-left -->
        <div class="scene-cell"><NowScene {enter} compact={corner} /></div>
        
        <!-- Title outline copy where it passes behind vinyl -->
        <div class="thru-cell" data-depth="0.05" aria-hidden="true"><GiantTitle text={giant} {enter} variant="thru" /></div>

        <!-- Blue Flax hairline notes -->
        <div class="notes-layer" data-depth="0.4" aria-hidden="true">
          <div class="hairline-notes" aria-hidden="true"></div>
        </div>

        <!-- Deck: type floating directly on page -->
        <section class="deck" aria-label="Player">
          <div class="title-block">
            <TrackFeature showThumb={false}>
              {#snippet actions()}
                {#if track}
                  <LikeButton {track} size={18} />
                  <AddToPlaylistPopover {track} align="right" />
                {/if}
              {/snippet}
            </TrackFeature>
          </div>

          <div class="tabs">
            <DeckSegmented />
            {#if lyricsStore.open && !forced}
              <button
                class="full-btn"
                class:on={full}
                aria-pressed={full}
                aria-label={full ? 'Leave full-page lyrics' : 'Full-page lyrics'}
                title={full ? 'Back to the turntable (Esc)' : 'Full-page lyrics'}
                onclick={() => (full = !full)}
              >
                <Icon name={full ? 'collapse' : 'expand'} size={16} />
                <span class="full-label">{full ? 'Exit full page' : 'Full page'}</span>
              </button>
            {/if}

          </div>

          <div class="region" id="deck-region" role="tabpanel" aria-labelledby={lyricsStore.open ? 'seg-lyrics' : 'seg-upnext'}>
            {#key lyricsStore.open}
              <div class="swap">
                {#if lyricsStore.open}
                  <LyricsPanel />
                {:else}
                  <UpNext />
                {/if}
              </div>
            {/key}
          </div>
        </section>

        <!-- WHITE slim glass transport pill -->
        <div class="pill">
          <PlayerCard />
        </div>

        <!-- IRIS tiny footer meta -->
        <footer class="foot" aria-hidden="true">
          <span class="lab">Groove/33 — No. {no}</span>
          <span class="hair"></span>
          <span class="lab mid">{footTitle}</span>
          <span class="hair"></span>
          <span class="lab">33⅓ rpm · Direct drive · {year}</span>
        </footer>
      </div>
    </div>
  </div>
</div>

<style>
  /* The page root sits inside the app's nav: a left rail (wide) or a top bar (narrow). */
  .now {
    position: relative;
    height: 100%;
    box-sizing: border-box;
    padding-left: var(--rail-w, 0px);
    padding-top: var(--nav-top, 0px);
  }
  /* The page box: the query container every size below is computed from; never scrolls. */
  .clip {
    --pad: clamp(16px, 4vw, 56px);
    position: relative;
    height: 100%;
    overflow: hidden;
    box-sizing: border-box;
    padding: clamp(14px, 2.4vh, 24px) var(--pad) clamp(14px, 2.6vh, 28px);
    container-type: size;
    isolation: isolate;
    background-color: color-mix(in oklab, var(--art-paper) var(--np-tint, 20%), var(--np-paper));
    transition: background-color var(--poster-fade, 0.6s);
  }
  .paper {
    position: absolute;
    inset: 0;
    z-index: 0;
    pointer-events: none;
  }

  /* The free space; the stage is centred in it and never stretched to fill it. */
  .area {
    position: relative;
    z-index: 1;
    height: 100%;
    display: grid;
    place-items: center;
    /* Sleeve stick-out left of the plinth, as a fraction of the turntable width (422/640). */
    --R: 0.659375;
  }
  .stage {
    position: relative;
    display: grid;
    min-width: 0;
    min-height: 0;
  }

  /* ---------- the giant title: two registered copies ---------- */
  .giant-cell,
  .thru-cell {
    min-width: 0;
    align-self: start;
    pointer-events: none;
    --band-h: var(--G);
    --giant-max: calc(var(--G) / 0.86);
    --giant-min: 28px;
  }
  .giant-cell {
    z-index: 0;
  }
  /*
   * The outline copy shows only where the fill is hidden: over the sleeve and the plinth.
   * Polygon in this cell's box (its left edge is the sleeve's left edge, its top the stage top):
   * the sleeve x 0..R+30/640, y G + Ht*56/560 .. G + Ht*508/560, joined to the plinth x
   * R+10/640..R+630/640 (of T), y G + Ht*8/560 .. G + Ht*544/560. Difference blending keeps the
   * hairline legible on the black plinth, the vinyl and any cover art.
   */
  .thru-cell {
    z-index: 3;
    --px0: calc(var(--T) * (var(--R) + 0.015625));
    --px1: calc(var(--T) * (var(--R) + 0.984375));
    --sy0: calc(var(--G) + var(--Ht) * 0.1);
    --sy1: calc(var(--G) + var(--Ht) * 0.907143);
    --py0: calc(var(--G) + var(--Ht) * 0.014286);
    --py1: calc(var(--G) + var(--Ht) * 0.971429);
    clip-path: polygon(
      0 var(--sy0),
      var(--px0) var(--sy0),
      var(--px0) var(--py0),
      var(--px1) var(--py0),
      var(--px1) var(--py1),
      var(--px0) var(--py1),
      var(--px0) var(--sy1),
      0 var(--sy1)
    );
    mix-blend-mode: difference;
    opacity: 0.5;
  }



  /* ---------- the scene ---------- */
  .scene-cell {
    position: relative;
    z-index: 2;
    min-width: 0;
    min-height: 0;
  }

  /* ---------- colour discs ---------- */
  .discs {
    position: absolute;
    inset: 0;
    z-index: -1;
    pointer-events: none;
  }
  .disc {
    position: absolute;
    border-radius: 50%;
    filter: blur(40px);
    opacity: 0.6;
    transition: background-color var(--poster-fade, 0.6s);
  }
  .disc.large {
    width: min(80cqw, 600px);
    aspect-ratio: 1;
    left: 10%;
    top: 20%;
  }
  .disc.medium {
    width: min(60cqw, 400px);
    aspect-ratio: 1;
    left: 60%;
    top: 50%;
  }
  .disc.small {
    width: min(40cqw, 300px);
    aspect-ratio: 1;
    left: 30%;
    top: 70%;
  }

  /* ---------- notes layer ---------- */
  .notes-layer {
    position: absolute;
    inset: 0;
    z-index: 1;
    pointer-events: none;
  }
  .hairline-notes {
    position: absolute;
    width: 100%;
    height: 100%;
    background: linear-gradient(135deg, transparent 65%, var(--led) 65.5%, transparent 66%);
    opacity: 0.4;
  }

  /* ---------- deck: type on the pane ---------- */
  .deck {
    container: deck / inline-size;
    position: relative;
    z-index: 4;
    min-width: 0;
    min-height: 0;
    display: grid;
    grid-template-rows: auto auto minmax(0, 1fr);
    gap: var(--space-4);
  }
  .title-block {
    min-width: 0;
  }
  .tabs {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }
  .full-btn {
    margin-left: auto;
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 34px;
    min-width: 34px;
    justify-content: center;
    padding: 0 8px;
    border-radius: var(--radius-pill);
    color: var(--np-fg-muted);
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    transition:
      color var(--dur-2) var(--ease-out),
      background-color var(--dur-2) var(--ease-out),
      transform var(--dur-2) var(--ease-out);
  }
  .full-btn:hover {
    color: var(--fg);
    background: color-mix(in oklab, var(--fg) 8%, transparent);
  }
  .full-btn:active {
    transform: scale(0.97);
  }
  .full-btn.on {
    color: var(--fg);
  }
  .full-btn:focus-visible {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: 2px;
  }
  /* Icon only until the deck has room for the word. */
  @container deck (width < 520px) {
    .full-label {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }
    .full-btn {
      padding: 0;
    }
  }
  .region {
    container-type: size;
    position: relative;
    min-height: 0;
    display: grid;
  }
  .swap {
    grid-area: 1 / 1;
    min-height: 0;
    animation: fade-up var(--dur-3) var(--ease-out) both;
  }
  :global([data-motion='reduced']) .swap {
    animation: none;
  }

  /* ---------- transport pill ---------- */
  .pill {
    container-type: inline-size;
    position: relative;
    z-index: 5;
    min-width: 0;
    box-sizing: border-box;
    padding: 14px 24px;
    border-radius: 999px;
    background: var(--np-glass);
    backdrop-filter: blur(14px);
    -webkit-backdrop-filter: blur(14px);
    box-shadow: var(--np-pill-shadow);
    --pc-gap: 12px;
    transition: background-color var(--poster-fade, 0.6s);
  }

  /* ---------- footer meta line ---------- */
  .foot {
    position: relative;
    z-index: 4;
    display: none;
    align-items: center;
    gap: var(--space-4);
    min-width: 0;
    padding-top: 14px;
    color: var(--np-fg-muted);
  }
  .lab {
    flex: none;
    font-size: 10.5px;
    font-weight: 500;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .lab.mid {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .hair {
    flex: 1 1 24px;
    min-width: 24px;
    height: 1px;
    background: var(--np-line-strong);
  }



  @keyframes fade-up {
    from {
      opacity: 0;
      translate: 0 12px;
    }
  }

  /* ---------- hero entrance (once per app load) ---------- */
  .enter .title-block,
  .enter .tabs,
  .enter .region,
  .enter .pill,
  .enter .foot {
    animation: fade-up 520ms var(--ease-out) both;
  }
  .enter .title-block {
    animation-delay: 380ms;
  }
  .enter .tabs {
    animation-delay: 440ms;
  }
  .enter .region {
    animation-delay: 500ms;
  }
  .enter .pill {
    animation-delay: 560ms;
  }
  .enter .foot {
    animation-delay: 620ms;
  }
  :global([data-motion='reduced']) .enter .title-block,
  :global([data-motion='reduced']) .enter .tabs,
  :global([data-motion='reduced']) .enter .region,
  :global([data-motion='reduced']) .enter .pill,
  :global([data-motion='reduced']) .enter .foot {
    animation: none;
  }

  /* Compact title block (short windows, lyrics views): no masthead row, one title line. */
  .area.lyrics-on .title-block,
  .area.corner .title-block {
    --tf-head: none;
    --tf-lines: 1;
    --tf-title: clamp(22px, 7cqi, 30px);
    --tf-gap: 4px;
    --tf-meta-gap: 6px;
  }

  /*
   * ================= wide: [sleeve room][turntable][gap][deck] =================
   * All sizes from the page box (cqw/cqh) and the window (vh/vw):
   *   g  = clamp(20px, 2.4cqw, 40px)          gap between plinth and deck type
   *   D  = clamp(320px, 30cqw, 460px)         deck column (type + 20px right inset)
   *   Rv = 100cqh - 88px (pill strip) - F     F = 34px footer, 0 under 700px tall
   *   T  = min( (100cqw - g - D) / 1.659375,  width: sleeve room + turntable + gap + deck
   *             max(Rv / 1.4, Rv - 180px) / 0.875,   height: band G + turntable
   *             62vh * 1.142857, 46vw )        the cap
   *   Ht = 0.875 T; G (giant band) = clamp(48px, Rv - Ht, 180px)
   * Stage = (1.659375 T + g + D) x (G + Ht + 88px + F), centred in the page box.
   */
  @container (aspect-ratio >= 1.2) and (width >= 840px) {
    .area {
      --g: clamp(20px, 2.4cqw, 40px);
      --D: clamp(320px, 30cqw, 460px);
      --below: 88px;
      --F: 34px;
      --Rv: calc(100cqh - var(--below) - var(--F));
      --T: min(
        calc((100cqw - var(--g) - var(--D)) / 1.659375),
        calc(max(var(--Rv) / 1.4, var(--Rv) - 180px) / 0.875),
        calc(62vh * 1.142857),
        46vw
      );
      --Ht: calc(var(--T) * 0.875);
      --G: clamp(48px, calc(var(--Rv) - var(--Ht)), 180px);
    }
    .stage {
      /* Turntable width for children */
      --scene-room: var(--R, 0.659375);
      --band-h: var(--G);
      --giant-min: 28px;
      --giant-max: calc(var(--G) / 0.86);
    }
    .stage {
      grid-template-columns: calc(var(--T) * var(--R)) var(--T) var(--g) var(--D);
      grid-template-rows: var(--G) var(--Ht) var(--below) var(--F);
    }
    .giant-cell,
    .thru-cell,
    .scene-cell,
    .discs,
    .notes-layer {
      grid-column: 1 / 3;
    }
    .giant-cell,
    .thru-cell {
      grid-row: 1;
    }
    .scene-cell,
    .discs,
    .notes-layer {
      grid-row: 1 / 3;
    }

    /* Type from the band's top to 44px above the scene's foot (the pill rises 30px into it). */
    .deck {
      grid-column: 4;
      grid-row: 1 / 3;
      margin-bottom: 44px;
      padding: 20px 20px 0 0;
    }
    /* Pill: from 90% across the turntable to the stage's right edge, its foot on the strip's
       foot; 118px tall, so it overlaps the plinth's lower-right corner by 30px. */
    .pill {
      grid-column: 2 / 5;
      grid-row: 2 / 4;
      align-self: end;
      margin-left: calc(var(--T) * 0.9);
    }
    .foot {
      grid-column: 1 / 5;
      grid-row: 4;
      display: flex;
    }

    /* Full-page lyrics: lyrics fill the page, the corner vinyl (Tc wide, no sleeve) sits bottom
       left, the pill pins to the bottom beside it. Tc = clamp(140px, 26cqh, 240px). */
    .area.corner {
      --Tc: clamp(140px, 26cqh, 240px);
    }
    .corner .stage {
      display: block;
      width: 100%;
      height: 100%;
    }
    .corner .giant-cell,
    .corner .thru-cell,
    .corner .foot {
      display: none;
    }
    .corner .scene-cell {
      position: absolute;
      left: 0;
      bottom: 0;
      width: var(--Tc);
      height: calc(var(--Tc) * 0.875);
    }
    .corner .pill {
      position: absolute;
      bottom: 0;
      left: calc(var(--Tc) + 24px);
      right: 0;
      width: min(640px, 100% - var(--Tc) - 24px);
      margin: 0 auto;
    }
    .corner .deck {
      position: absolute;
      top: 0;
      left: 0;
      right: 0;
      bottom: calc(max(var(--Tc) * 0.875, 118px) + 16px);
      width: min(100%, 980px);
      margin: 0 auto;
      padding: 0;
      animation: fade-up var(--dur-3) var(--ease-out) both;
    }
    .corner .region {
      --lyric-size: clamp(24px, 4.2cqi, 54px);
      --lyric-gap: clamp(14px, 2.6cqh, 30px);
    }
  }
  /* Wide but under 700px tall: no footer line. Under 560px: compact title block too. */
  @container (aspect-ratio >= 1.2) and (width >= 840px) and (height < 700px) {
    .area {
      --F: 0px;
    }
    .foot {
      display: none;
    }
  }
  @container (aspect-ratio >= 1.2) and (width >= 840px) and (height < 560px) {
    .title-block {
      --tf-head: none;
      --tf-lines: 1;
      --tf-title: clamp(22px, 7cqi, 30px);
      --tf-gap: 4px;
      --tf-meta-gap: 6px;
    }
    .deck {
      gap: var(--space-3);
    }
  }
  /* Wide windows: the gutters carry the swatch column and the vertical text. */


  /*
   * ================= stacked: giant band, scene, deck, pill =================
   *   SW = min(100cqw, 640px); G = clamp(24px, 6cqh, 72px)
   *   Ht = max(90px, min(SW / 1.659375 * 0.875, 42cqh, 100cqh - G - fixed)), T = Ht / 0.875
   *   fixed = what the rest needs: 545px tall (full title, tabs, a 160px region, pill, gaps),
   *           278px under 640px tall (compact title 94 + tabs 34 + 10, pill 116, gaps 18 + 6).
   */
  @container (aspect-ratio < 1.2) or (width < 840px) {
    .area {
      --SW: min(100cqw, 640px);
      --G: clamp(24px, 6cqh, 72px);
      --fixed: 545px;
      --Ht: max(90px, min(calc(var(--SW) / 1.659375 * 0.875), 42cqh, calc(100cqh - var(--G) - var(--fixed))));
      --T: calc(var(--Ht) / 0.875);
      --scene-detail: none;
    }
    .stage {
      /* Turntable width for children */
      --scene-room: var(--R, 0.659375);
      --band-h: var(--G);
      --giant-min: 18px;
      --giant-max: calc(var(--G) / 0.86);
      width: var(--SW);
      height: 100%;
      grid-template-columns: minmax(0, 1fr) calc(var(--T) * var(--R)) var(--T) minmax(0, 1fr);
      grid-template-rows: var(--G) var(--Ht) minmax(0, 1fr) auto;
    }
    .giant-cell,
    .thru-cell {
      grid-column: 2 / 4;
      grid-row: 1;
      --giant-min: 18px;
    }
    .scene-cell,
    .discs,
    .notes-layer {
      grid-column: 2 / 4;
      grid-row: 1 / 3;
    }

    .deck {
      grid-column: 1 / -1;
      grid-row: 3;
      margin-top: 10px;
      gap: var(--space-3);
    }
    .pill {
      grid-column: 1 / -1;
      grid-row: 4;
      margin-top: 8px;
      padding: 10px 16px;
      border-radius: 32px;
    }

    /* Lyrics layer: deck over the whole page, the corner vinyl top right beside the title,
       the pill at the bottom. Tc = clamp(72px, 22cqw, 96px). */
    .area.corner {
      --Tc: clamp(72px, 22cqw, 96px);
    }
    .corner .stage {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: minmax(0, 1fr) auto;
    }
    .corner .giant-cell,
    .corner .thru-cell {
      display: none;
    }
    .corner .scene-cell {
      position: absolute;
      top: 0;
      right: 0;
      width: var(--Tc);
      height: calc(var(--Tc) * 0.875);
    }
    .corner .deck {
      grid-column: 1;
      grid-row: 1;
      margin-top: 0;
      animation: fade-up var(--dur-3) var(--ease-out) both;
    }
    .corner .title-block {
      padding-right: calc(var(--Tc) + 12px);
      min-height: calc(var(--Tc) * 0.875);
    }
    .corner .pill {
      grid-column: 1;
      grid-row: 2;
    }
    .corner .region {
      --lyric-size: clamp(22px, 6.4cqi, 40px);
    }
  }
  @container ((aspect-ratio < 1.2) or (width < 840px)) and (height < 640px) {
    .area {
      --fixed: 278px;
    }
    .title-block {
      --tf-head: none;
      --tf-lines: 1;
      --tf-title: clamp(22px, 7cqi, 30px);
      --tf-gap: 4px;
      --tf-meta-gap: 6px;
    }
    .area:not(.lyrics-on) .region {
      display: none;
    }
  }

  :global([data-motion='reduced']) .corner .deck {
    animation: none;
  }
</style>
