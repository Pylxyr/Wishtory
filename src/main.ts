import './styles/fonts.css';
import './styles/tokens.css';
import './styles/games.css';
import './styles/base.css';
import './styles/fields.css';
import './styles/transitions.css';
import { mount } from 'svelte';
import App from './App.svelte';

export default mount(App, { target: document.getElementById('app')! });
