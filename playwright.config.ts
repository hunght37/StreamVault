import { defineConfig } from '@playwright/test';

// Ensure local loopback Vite + mock servers are never routed through host HTTP proxies
delete process.env.http_proxy;
delete process.env.https_proxy;
delete process.env.HTTP_PROXY;
delete process.env.HTTPS_PROXY;
process.env.NO_PROXY = '127.0.0.1,localhost';

export default defineConfig({
    testDir: './tests/e2e',
    timeout: 30_000,
    expect: {
        timeout: 7_500,
    },
    fullyParallel: false,
    workers: 1,
    retries: 0,
    reporter: [['list']],
    use: {
        baseURL: 'http://127.0.0.1:1420',
        channel: 'msedge',
        headless: true,
        viewport: { width: 1280, height: 800 },
        launchOptions: {
            args: ['--no-proxy-server'],
        },
        trace: 'retain-on-failure',
    },
    webServer: {
        command: 'pnpm exec vite --host 127.0.0.1',
        url: 'http://127.0.0.1:1420',
        reuseExistingServer: false,
        timeout: 60_000,
    },
});
