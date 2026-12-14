import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

const rootEl = document.getElementById('root');
if (rootEl) {
    createRoot(rootEl).render(
        <StrictMode>
            <main style={{ padding: 24, fontFamily: 'system-ui, sans-serif' }}>
                <h1>StreamVault</h1>
                <p>Desktop runtime initialized.</p>
            </main>
        </StrictMode>
    );
}
