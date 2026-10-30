import { mount } from 'svelte';
// Bundled, open-licensed fonts (SIL OFL 1.1). Served from the app bundle, no CDN.
import '@fontsource-variable/inter-tight/wght.css';
import '@fontsource/silkscreen/latin-400.css';
import './styles/tokens.css';
import './styles/global.css';
import { isMiniView } from './lib/mini/protocol';

const target = document.getElementById('app');
if (!target) throw new Error('#app element missing');

// `?view=mini` is the mini player window; everything else is the full app.
const { default: Root } = isMiniView() ? await import('./mini/MiniApp.svelte') : await import('./App.svelte');

export default mount(Root, { target });
