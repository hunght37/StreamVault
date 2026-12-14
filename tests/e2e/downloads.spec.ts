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

test('enqueue download, pause/resume in Queue & Action Needed, open Offline Library & OfflineDetailPage', async ({
    page,
}) => {
    await installTauriShim(page, { mockBaseUrl: mocks.baseUrl });
    await page.goto('/');

    // Add Xtream source and enqueue a movie download from VodDetailPage
    await page.locator('nav button[data-route="sources"]').click();
    await page.getByRole('button', { name: 'Add M3U' }).first().click();
    const addDialog = page.getByRole('dialog');
    await addDialog.getByRole('radio', { name: 'Xtream Codes' }).click();
    await addDialog.getByLabel('Title').fill('VOD Source');
    await addDialog.getByLabel('Server URL').fill(mocks.xtreamBaseUrl);
    await addDialog.getByLabel('Username').fill('demo');
    await addDialog.getByLabel('Password', { exact: true }).fill('demo');
    await addDialog.getByRole('button', { name: 'Add Xtream' }).click();
    await expect(addDialog).toBeHidden();

    await page.locator('nav button[data-route="movies"]').click();
    await page.getByText('Black Harbor').click();
    await page.getByRole('button', { name: 'Download', exact: true }).click();

    // Go to Downloads page
    await page.locator('nav button[data-route="downloads"]').click();
    await expect(
        page.getByRole('heading', { name: 'Downloads' })
    ).toBeVisible();

    // Active tab: pause download
    await expect(
        page.getByRole('heading', { name: 'Black Harbor' })
    ).toBeVisible();
    await page.getByRole('button', { name: 'Pause' }).click();

    // Needs attention tab: resume download (completes)
    await page.getByRole('radio', { name: /Needs attention/i }).click();
    await expect(page.getByText('Paused')).toBeVisible();
    await page.getByRole('button', { name: 'Resume' }).click();

    // Offline library tab: inspect card & open OfflineDetailPage
    await page.getByRole('radio', { name: /Offline library/i }).click();
    await expect(page.getByText('Offline', { exact: true })).toBeVisible();
    await page.getByRole('button', { name: 'Black Harbor', exact: true }).click();

    await expect(
        page.getByRole('heading', { name: 'Black Harbor' })
    ).toBeVisible();
    await expect(
        page.getByText(/signal anomalies in a misty coastal port/i)
    ).toBeVisible();
    await expect(
        page.getByRole('button', { name: 'Play offline' })
    ).toBeVisible();
});
