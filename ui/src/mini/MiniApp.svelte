<script lang="ts">
  import { onDestroy } from 'svelte';
  import { createRemoteModel } from '../lib/mini/model.svelte';
  import MiniPlayer from './MiniPlayer.svelte';

  // Separate window (Tauri webview window or browser popup): talk to the main window remotely.
  const model = createRemoteModel();
  onDestroy(() => model.dispose());
</script>

<MiniPlayer {model} win={window} />
