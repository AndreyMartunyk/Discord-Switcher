import React from 'react';
import { createRoot } from 'react-dom/client';
import './styles.css';

const params = new URLSearchParams(window.location.search);
const isOverlay = params.get('view') === 'overlay';

async function mount() {
  const root = document.getElementById('root')!;

  if (isOverlay) {
    // Overlay: minimal body reset for transparent window
    document.body.style.background = 'transparent';
    document.body.style.overflow = 'hidden';
    const { default: Overlay } = await import('./Overlay');
    createRoot(root).render(<Overlay />);
  } else {
    const { default: App } = await import('./App');
    const { LanguageProvider } = await import('./i18n/LanguageContext');
    // App wraps itself in LanguageProvider internally
    createRoot(root).render(
      <React.StrictMode>
        <App />
      </React.StrictMode>,
    );
  }
}

mount();
