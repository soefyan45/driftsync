import { mount } from 'svelte';
import './app.css';

// Dev only: a fake backend when the page is opened in a plain browser.
if (import.meta.env.DEV && !window.__TAURI_INTERNALS__) await import('./dev-mock.js');

const { default: App } = await import('./App.svelte');
const { setWindowTheme } = await import('./lib/api.js');

// Apply the saved theme before the first paint (absent = follow the system),
// and make the window's title bar follow it.
const theme = localStorage.getItem('theme');
if (theme === 'light' || theme === 'dark') document.documentElement.dataset.theme = theme;
setWindowTheme(theme);

mount(App, { target: document.getElementById('app') });
