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

test('add Xtream source via mock server, browse Live/VOD/Series, open VOD detail and Series seasons', async ({
    page,
}) => {
    await installTauriShim(page, { mockBaseUrl: mocks.baseUrl });
    await page.goto('/');

    // Add Xtream source
    await page.locator('nav button[data-route="sources"]').click();
    await page.getByRole('button', { name: 'Add M3U' }).first().click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('radio', { name: 'Xtream Codes' }).click();

    await dialog.getByLabel('Source title').fill('Synthetic Xtream');
    await dialog.getByLabel('Server URL').fill(mocks.xtreamBaseUrl);
    await dialog.getByLabel('Username').fill('demo');
    await dialog.getByLabel('Password', { exact: true }).fill('demo');
    await dialog.getByRole('button', { name: 'Add Xtream' }).click();

    await expect(dialog).toBeHidden();
    await expect(
        page.getByRole('main').getByText('Synthetic Xtream')
    ).toBeVisible();

    // Browse Live TV
    await page.locator('nav button[data-route="live"]').click();
    const channelList = page.getByTestId('virtualized-channel-list');
    await expect(channelList.getByText('Xtream Aurora Live')).toBeVisible();
    await expect(channelList.getByText('Xtream Atlas Sports')).toBeVisible();

    // Browse Movies & open VOD detail
    await page.locator('nav button[data-route="movies"]').click();
    await expect(page.getByText('Black Harbor')).toBeVisible();
    await page.getByText('Black Harbor').click();

    await expect(
        page.getByRole('heading', { name: 'Black Harbor' })
    ).toBeVisible();
    await expect(
        page.getByText(/signal anomalies in a misty coastal port/i)
    ).toBeVisible();
    await expect(
        page.getByRole('button', { name: 'Play', exact: true })
    ).toBeVisible();
    await expect(
        page.getByRole('button', { name: 'Download', exact: true })
    ).toBeVisible();

    // Browse Series & inspect seasons
    await page.locator('nav button[data-route="series"]').click();
    await expect(page.getByText('Skyline Sentinels')).toBeVisible();
    await page.getByText('Skyline Sentinels').click();

    await expect(
        page.getByRole('heading', { name: 'Skyline Sentinels' })
    ).toBeVisible();
    await expect(page.getByRole('tab', { name: /Season 1/i })).toBeVisible();
    await expect(page.getByText('First Beacon')).toBeVisible();

    await page.getByRole('tab', { name: /Season 2/i }).click();
    await expect(page.getByText('Solar Return')).toBeVisible();
});
