import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { start } from '../stores/app';
import '../styles/index.css';
import { App } from './App';

// The browser menu (Reload, Save as, ...) has no place in a desktop application.
window.addEventListener('contextmenu', (e) => {
  if (!(e.target instanceof HTMLInputElement)) e.preventDefault();
});

void start();
const root = document.getElementById('root');
if (root) createRoot(root).render(<StrictMode><App /></StrictMode>);
