import { expect, test } from '@playwright/test';
import { startMockServers, type MockServersHandle } from './support/mock-servers';
import { installTauriShim } from './support/tauri-shim';

let mocks: MockServersHandle;

test.beforeAll(async () => {
    mocks = await startMockServers();
});

test.afterAll(async () => {
    await mocks.stop();
});

test('startup shell, rail navigation, command palette, shortcuts dialog, and en/vi language switch', async ({
    page,
}) => {
    await installTauriShim(page, { mockBaseUrl: mocks.baseUrl });
    await page.goto('/');

    // Titlebar & LeftRail
    const titlebar = page.getByRole('banner');
    await expect(titlebar.getByText('StreamVault')).toBeVisible();
    await expect(titlebar.getByRole('button', { name: 'Minimize' })).toBeVisible();
    await expect(titlebar.getByRole('button', { name: 'Maximize' })).toBeVisible();
    await expect(titlebar.getByRole('button', { name: 'Close' })).toBeVisible();

    // Navigate across left rail routes
    const railRoutes = [
        { route: 'sources', heading: 'My sources' },
        { route: 'live', heading: 'Live TV' },
        { route: 'epg', heading: 'Programme guide' },
        { route: 'downloads', heading: 'Downloads' },
        { route: 'dvr', heading: 'Live DVR' },
        { route: 'settings', heading: 'Settings' },
    ];

    for (const entry of railRoutes) {
        await page.locator(`nav button[data-route="${entry.route}"]`).click();
        await expect(
            page.locator(`nav button[data-route="${entry.route}"]`)
        ).toHaveAttribute('aria-current', 'page');
        await expect(
            page.getByRole('heading', { name: entry.heading }).first()
        ).toBeVisible();
    }

    // Ctrl+K Command Palette
    await page.keyboard.press('Control+k');
    const paletteDialog = page.getByRole('dialog', { name: 'Command palette' });
    await expect(paletteDialog).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(paletteDialog).toBeHidden();

    // '?' Keyboard Shortcuts Dialog (outside inputs)
    await page.getByRole('heading', { name: 'Settings' }).click();
    await page.keyboard.press('?');
    const shortcutsDialog = page.getByRole('dialog', {
        name: 'Keyboard shortcuts',
    });
    await expect(shortcutsDialog).toBeVisible();
    await shortcutsDialog
        .getByRole('button', { name: 'Close', exact: true })
        .click();
    await expect(shortcutsDialog).toBeHidden();

    // Switch language en -> vi -> en in Settings -> General
    await page.locator('nav button[data-route="settings"]').click();
    await page.getByRole('radio', { name: 'Tiếng Việt' }).click();
    await expect(
        page.getByRole('heading', { name: 'Cài đặt' })
    ).toBeVisible();
    await expect(
        page.locator('nav button[data-route="sources"]')
    ).toHaveAttribute('aria-label', 'Nguồn phát');

    await page.getByRole('radio', { name: 'English' }).click();
    await expect(
        page.getByRole('heading', { name: 'Settings' })
    ).toBeVisible();
});
