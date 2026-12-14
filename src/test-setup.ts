import '@testing-library/jest-dom/vitest';
import { cleanup } from '@testing-library/react';
import { afterEach } from 'vitest';
import { initI18n } from './i18n';
import { setTauriInvokeDriver } from './ipc/tauriBridge';

initI18n('en');

afterEach(() => {
    cleanup();
    setTauriInvokeDriver(null);
});
