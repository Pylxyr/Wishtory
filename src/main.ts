import './styles/fonts.css';
import './styles/tokens.css';
import './styles/games.css';
import './styles/base.css';
import './styles/fields.css';
import './styles/transitions.css';
import './styles/opens.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { fontsReady } from './shell/fonts';

const fonts = fontsReady();
const showGallery = import.meta.env.VITE_MOCK === '1' && new URLSearchParams(location.search).has('gallery');
const gallery = showGallery ? (await import('./dev/Gallery.svelte')).default : undefined;
await fonts; // and with it the window, which `App` shows once it is mounted
mount(App, { target: document.getElementById('app')!, props: { gallery } });
