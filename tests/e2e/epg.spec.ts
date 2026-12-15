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

    // Adjust EPG offset (keep shifted Nightline Horizon inside current local calendar day)
    const safeOffset = new Date().getHours() >= 21 ? '-60' : '60';
    const offsetInput = page.getByLabel('EPG time offset');
    await offsetInput.fill(safeOffset);
    await expect(offsetInput).toHaveValue(safeOffset);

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
    await progDialog.getByRole('button', { name: 'Close', exact: true }).click();

    // Paste XML EPG mode
    await page.getByRole('radio', { name: 'Paste XML' }).click();
    const now = new Date();
    const noonUtc = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 12, 0, 0);
    const noonEndUtc = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 14, 0, 0);
    const pad = (n: number) => String(n).padStart(2, '0');
    const fmt = (d: Date) =>
        `${d.getUTCFullYear()}${pad(d.getUTCMonth() + 1)}${pad(d.getUTCDate())}${pad(d.getUTCHours())}${pad(d.getUTCMinutes())}${pad(d.getUTCSeconds())} +0000`;
    const pastedXml = `<?xml version="1.0" encoding="UTF-8"?><tv><channel id="aurora-news.fictional"><display-name>Aurora News HD</display-name></channel><programme start="${fmt(noonUtc)}" stop="${fmt(noonEndUtc)}" channel="aurora-news.fictional"><title>Pasted Special Bulletin</title></programme></tv>`;
    await page.getByLabel('XMLTV content').fill(pastedXml);
    await page.getByRole('button', { name: 'EPG import' }).click();
    await expect(listScroll.getByText('Pasted Special Bulletin')).toBeVisible();
});
