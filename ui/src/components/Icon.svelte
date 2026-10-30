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
  } as const;

  export type IconName = keyof typeof PATHS;
  const FILLED = new Set<IconName>(['play', 'pause', 'next', 'prev']);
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
