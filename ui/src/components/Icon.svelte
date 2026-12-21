<script lang="ts" module>
  // 24x24 stroke icons drawn for this app.
  const PATHS = {
    play: 'M8 5.5v13l10.5-6.5z',
    pause: 'M8 5h3v14H8zM13 5h3v14h-3z',
    next: 'M3.5 6.5v11L11 12zM11 6.5v11l7.5-5.5zM18.7 6h1.8v12h-1.8z',
    prev: 'M20.5 6.5v11L13 12zM13 6.5v11L5.5 12zM3.5 6h1.8v12H3.5z',
    search: 'M10.5 4a6.5 6.5 0 1 1 0 13 6.5 6.5 0 0 1 0-13zM15.5 15.5 20 20',
    close: 'M6 6l12 12M18 6 6 18',
    plus: 'M12 5v14M5 12h14',
    check: 'M5 12.5l4.5 4.5L19 7.5',
    chevronDown: 'M6 9.5l6 6 6-6',
    chevronUp: 'M6 14.5l6-6 6 6',
    arrowLeft: 'M19 12H5M11 6l-6 6 6 6',
    note: 'M9 18.5a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM9 18.5V5l11-2v13.5M20 16.5a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z',
    video: 'M3.5 6.5h12v11h-12zM15.5 10.5l5-3v9l-5-3',
    sun: 'M12 8a4 4 0 1 1 0 8 4 4 0 0 1 0-8zM12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4',
    moon: 'M19.5 14.5A8 8 0 0 1 9.5 4.5a8 8 0 1 0 10 10z',
    volume: 'M4 9.5h3.5L12 5.5v13l-4.5-4H4zM15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11',
    mute: 'M4 9.5h3.5L12 5.5v13l-4.5-4H4zM16 9.5l5 5M21 9.5l-5 5',
    queue: 'M4 6.5h12M4 11.5h12M4 16.5h7M17 14v6M14 17h6',
    alert: 'M12 3.5 21.5 20h-19zM12 10v4.5M12 17.2v.1',
    retry: 'M19.5 12a7.5 7.5 0 1 1-2.2-5.3M19.5 4.5v4h-4',
    keyboard: 'M3 6.5h18v11H3zM6.5 10h1M10 10h1M13.5 10h1M17 10h.5M7.5 14h9',
    broadcast:
      'M12 11a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3zM8.5 9a5 5 0 0 0 0 7M15.5 9a5 5 0 0 1 0 7M5.5 6.5a9 9 0 0 0 0 12M18.5 6.5a9 9 0 0 1 0 12',
    disc: 'M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18zM12 9.5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5z',
    miniPlayer: 'M3.5 5h17v14h-17zM12.5 12h5.5v4.5h-5.5z',
    expand: 'M14 4.5h5.5V10M19.5 4.5 13 11M10 19.5H4.5V14M4.5 19.5 11 13',
    list: 'M8.5 7h11M8.5 12h11M8.5 17h11M4.5 7h.01M4.5 12h.01M4.5 17h.01',
    repeat: 'M7 7h10l-2.5-2.5M17 7v3M17 17H7l2.5 2.5M7 17v-3',
    repeatOne: 'M7 7h10l-2.5-2.5M17 7v3M17 17H7l2.5 2.5M7 17v-3M11.6 10.4h1.2v3.2',
    shuffle: 'M4 6.5h3.2c1 0 1.9.5 2.4 1.3l4.8 7.4c.5.8 1.4 1.3 2.4 1.3H20M4 17.5h3.2c1 0 1.9-.5 2.4-1.3l.8-1.2M14.6 8.7l.8-1.2c.5-.8 1.4-1.3 2.4-1.3H20M17.5 3.5 20 6l-2.5 2.5M17.5 15 20 17.5 17.5 20',
    trash: 'M5 7h14M9.5 7V5.5h5V7M6.5 7l.8 12h9.4l.8-12M10 10.5v5.5M14 10.5v5.5',
    grip: 'M9 7h.01M15 7h.01M9 12h.01M15 12h.01M9 17h.01M15 17h.01',
    heart: 'M12 20.5 4.3 12.6a4.6 4.6 0 0 1 6.5-6.5l1.2 1.2 1.2-1.2a4.6 4.6 0 1 1 6.5 6.5z',
    heartFilled: 'M12 20.5 4.3 12.6a4.6 4.6 0 0 1 6.5-6.5l1.2 1.2 1.2-1.2a4.6 4.6 0 1 1 6.5 6.5z',
    folder: 'M3.5 7.5a2 2 0 0 1 2-2h3.3l2 2.2h7.7a2 2 0 0 1 2 2v7.6a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z',
    clock: 'M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18zM12 7.5V12l3 2',
    library: 'M4 5v14M8.5 5v14M13.5 6l4.8 1.3-3.6 13.5-4.8-1.3zM8.5 5H4M8.5 19H4',
    sparkle: 'M12 3.5c.6 3.9 1.6 4.9 5.5 5.5-3.9.6-4.9 1.6-5.5 5.5-.6-3.9-1.6-4.9-5.5-5.5 3.9-.6 4.9-1.6 5.5-5.5zM18.5 15c.3 1.6.7 2 2.3 2.3-1.6.3-2 .7-2.3 2.3-.3-1.6-.7-2-2.3-2.3 1.6-.3 2-.7 2.3-2.3z',
    arrowUpRight: 'M7 17 17 7M8.5 7H17v8.5',
    more: 'M6 12h.01M12 12h.01M18 12h.01',
    edit: 'M4 20h4L18.5 9.5a2 2 0 0 0-2.8-2.8L5 17zM14.5 8l2.5 2.5',
    /* Play next: a play arrow jumping to the top of a list. */
    playNext: 'M4 5.5l5 3.5-5 3.5zM12.5 9h7.5M4 15.5h16M4 19.5h16',
    /* Reduce motion: a ball with speed lines. */
    motion: 'M15 7.5a4.5 4.5 0 1 1 0 9 4.5 4.5 0 0 1 0-9zM3 9h5M2.5 12h4.5M3 15h5',
    /* Add to playlist: a music note with a plus (distinct from the queue list icon). */
    playlistAdd: 'M10 17.5a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM10 17.5V5l6.5-1.5M17.5 11v8M13.5 15h8',
    /* Share: an arrow leaving a tray. */
    share: 'M12 14.5V4M8 8l4-4 4 4M5 12.5V19h14v-6.5',
    /* Settings: a cog (ring with a hub and eight teeth). */
    settings:
      'M12 5.5a6.5 6.5 0 1 1 0 13 6.5 6.5 0 0 1 0-13zM12 9.5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5zM12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1',
    /* Shelf scroll arrows (Home feed). */
    chevronLeft: 'M14.5 6l-6 6 6 6',
    chevronRight: 'M9.5 6l6 6-6 6',
    /* Collapse: the expand arrows pointing back in (leave full page). */
    collapse: 'M4.5 10H10V4.5M10 10 3.5 3.5M19.5 14H14v5.5M14 14l6.5 6.5',
  } as const;

  export type IconName = keyof typeof PATHS;
  const FILLED = new Set<IconName>(['play', 'pause', 'next', 'prev', 'heartFilled']);
</script>

<script lang="ts">
  interface Props {
    name: IconName;
    size?: number;
    stroke?: number;
  }
  let { name, size = 20, stroke = 1.7 }: Props = $props();
  const filled = $derived(FILLED.has(name));
</script>

<svg
  class="icon"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  aria-hidden="true"
  focusable="false"
  fill={filled ? 'currentColor' : 'none'}
  stroke="currentColor"
  stroke-width={filled ? 0 : stroke}
  stroke-linecap="round"
  stroke-linejoin="round"
>
  <path d={PATHS[name]} />
</svg>

<style>
  .icon {
    display: block;
    flex: none;
  }
</style>
