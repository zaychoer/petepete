import './app.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { initSentry } from './lib/sentry';

initSentry();

mount(App, {
  target: document.getElementById('app')!,
});

if (typeof window !== 'undefined' && 'serviceWorker' in navigator && import.meta.env.PROD) {
  window.addEventListener('load', () => {
    navigator.serviceWorker.register('/sw.js').catch(() => {});
  });
}
