import './app.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { initSentry } from './lib/sentry';

initSentry();

mount(App, {
  target: document.getElementById('app')!,
});
