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

test('import XMLTV, inspect Timeline and List views, adjust EPG offset, and open ProgramDetailDialog', async ({
    page,
}) => {
    await installTauriShim(page, { mockBaseUrl: mocks.baseUrl });
    await page.goto('/');

    // Import M3U playlist first so EPG view has channels to display
    await page.locator('nav button[data-route="sources"]').click();
    await page.getByRole('button', { name: 'Add M3U' }).first().click();
    const addDialog = page.getByRole('dialog');
    await addDialog
        .getByPlaceholder('https://example.invalid/playlist.m3u8')
        .fill(mocks.m3uUrl);
    await addDialog.getByRole('button', { name: 'Add M3U' }).click();
    await expect(addDialog).toBeHidden();

    // Navigate to Guide (EPG)
    await page.locator('nav button[data-route="epg"]').click();
    await expect(
        page.getByRole('heading', { name: 'Programme guide' })
    ).toBeVisible();

    // Import XMLTV from mock server
    await page.getByLabel('EPG sources').fill(mocks.xmltvUrl);
    await page.getByRole('button', { name: 'EPG import' }).click();

    // Timeline view shows imported programmes
    const timeline = page.getByTestId('epg-timeline-scroll');
    await expect(timeline).toBeVisible();
    await expect(timeline.getByText('Global Evening Desk')).toBeVisible();
    await expect(timeline.getByText('Nightline Horizon')).toBeVisible();

    // Adjust EPG offset
    const offsetInput = page.getByLabel('EPG time offset');
    await offsetInput.fill('60');
    await expect(offsetInput).toHaveValue('60');

    // Switch to List view
    await page.getByRole('radio', { name: 'List' }).click();
    const listScroll = page.getByTestId('epg-list-scroll');
    await expect(listScroll).toBeVisible();
    await expect(listScroll.getByText('Global Evening Desk')).toBeVisible();

    // Open ProgramDetailDialog
    await listScroll.getByText('Nightline Horizon').click();
    const progDialog = page.getByRole('dialog', {
        name: 'Nightline Horizon',
    });
    await expect(progDialog).toBeVisible();
    await expect(
        progDialog.getByText(/Upcoming synthetic broadcast/i)
    ).toBeVisible();
    await expect(
        progDialog.getByRole('button', { name: 'Schedule recording' })
    ).toBeVisible();
});
