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

test('start/stop manual DVR recording and schedule/cancel future DVR recording', async ({
    page,
}) => {
    await installTauriShim(page, { mockBaseUrl: mocks.baseUrl });
    await page.goto('/');

    await page.locator('nav button[data-route="dvr"]').click();
    await expect(
        page.getByRole('heading', { name: 'Live DVR' })
    ).toBeVisible();

    // Start manual recording
    await page.getByRole('button', { name: 'Record channel' }).click();
    const dialog = page.getByRole('dialog', { name: 'Record channel' });
    await expect(dialog).toBeVisible();
    await dialog.getByLabel('Channel name').fill('Aurora News HD');
    await dialog.getByLabel('Stream URL').fill(mocks.liveHlsUrl);
    await dialog
        .getByLabel('Programme title (optional)')
        .fill('Evening Desk');
    await dialog.getByRole('button', { name: 'Record channel' }).click();
    await expect(dialog).toBeHidden();

    await expect(page.getByText('Aurora News HD')).toBeVisible();
    await expect(page.getByText('Recording', { exact: true })).toBeVisible();

    // Stop manual recording
    await page.getByRole('button', { name: 'Stop recording' }).click();
    await expect(page.getByText('Completed', { exact: true })).toBeVisible();

    // Switch to Scheduled tab and create future schedule
    await page.getByRole('radio', { name: /Scheduled/i }).click();
    const scheduleForm = page.getByRole('form', { name: 'Schedule recording' });
    await scheduleForm.getByLabel('Channel name').fill('Atlas Sports 1');
    await scheduleForm.getByLabel('Stream URL').fill(mocks.liveHlsUrl);
    await scheduleForm
        .getByLabel('Programme title (optional)')
        .fill('Cup Final');
    await scheduleForm
        .getByRole('button', { name: 'Schedule recording' })
        .click();

    await expect(page.getByText('Atlas Sports 1')).toBeVisible();
    await expect(page.getByText('Cup Final')).toBeVisible();

    // Cancel scheduled recording
    await page.getByRole('button', { name: 'Cancel schedule' }).click();
    await expect(page.getByText('No scheduled recordings')).toBeVisible();

    // Add M3U inside Live DVR and verify channels auto-appear for 1-click recording
    await page.getByRole('radio', { name: /Recordings/i }).click();
    await page.getByRole('button', { name: 'Add M3U' }).click();
    const m3uDialog = page.getByRole('dialog');
    await expect(m3uDialog).toBeVisible();
    await m3uDialog
        .getByPlaceholder('https://example.invalid/playlist.m3u8')
        .fill(mocks.m3uUrl);
    await m3uDialog.getByRole('button', { name: 'Add M3U' }).click();
    await expect(m3uDialog).toBeHidden();

    const browser = page.getByTestId('dvr-channel-browser');
    await expect(browser).toBeVisible();
    await expect(browser.getByText('Atlas Sports 1')).toBeVisible();
    await browser.getByRole('button', { name: 'Record Atlas Sports 1' }).click();
    await expect(
        page.getByRole('heading', { name: 'Atlas Sports 1' })
    ).toBeVisible();
});
