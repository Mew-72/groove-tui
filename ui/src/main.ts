import { mount } from 'svelte';
// Bundled, open-licensed fonts (SIL OFL 1.1). Served from the app bundle, no CDN.
import '@fontsource-variable/inter-tight/wght.css';
import '@fontsource/silkscreen/latin-400.css';
// High-contrast transitional serif for the Library page's editorial headings (SIL OFL 1.1).
import '@fontsource/instrument-serif/latin-400.css';
import '@fontsource/instrument-serif/latin-400-italic.css';
import './styles/tokens.css';
import './styles/now-tokens.css';
import './styles/global.css';
import './styles/hero.css';
import { isMiniView } from './lib/mini/protocol';

const target = document.getElementById('app');
if (!target) throw new Error('#app element missing');

// `?view=mini` is the mini player window; everything else is the full app.
const { default: Root } = isMiniView() ? await import('./mini/MiniApp.svelte') : await import('./App.svelte');

const app = mount(Root, { target });
// The CSS-only pre-splash in index.html covers the gap before Svelte's first paint.
document.getElementById('pre-splash')?.remove();
document.documentElement.classList.remove('booting');

export default app;
