import { mount } from 'svelte';
import App from './App.svelte';
import './app.css';

// Apply the saved theme before the first paint (absent = follow the system).
const theme = localStorage.getItem('theme');
if (theme === 'light' || theme === 'dark') document.documentElement.dataset.theme = theme;

mount(App, { target: document.getElementById('app') });
