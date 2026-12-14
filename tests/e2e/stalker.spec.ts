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

test('add Stalker source with 00:1A:79 MAC normalization + discovery, browse and resolve stream', async ({
    page,
}) => {
    await installTauriShim(page, { mockBaseUrl: mocks.baseUrl });
    await page.goto('/');

    await page.locator('nav button[data-route="sources"]').click();
    await page.getByRole('button', { name: 'Add M3U' }).first().click();

    const dialog = page.getByRole('dialog');
    await dialog.getByRole('radio', { name: 'Stalker portal' }).click();

    await dialog.getByLabel('Title').fill('Synthetic Stalker');
    await dialog.getByLabel('Server URL').fill(mocks.stalkerDiscoveryBaseUrl);

    const macInput = dialog.getByLabel('MAC address');
    await macInput.fill('00-1a-79-12-34-56');
    await macInput.blur();
    await expect(macInput).toHaveValue('00:1A:79:12:34:56');

    // Run endpoint discovery
    await dialog.getByRole('button', { name: 'Test credentials' }).click();
    await expect(
        dialog.getByText(/stalker_portal\/server\/load\.php/i)
    ).toBeVisible();

    await dialog.getByRole('button', { name: 'Add Stalker' }).click();
    await expect(dialog).toBeHidden();
    await expect(page.getByRole('main').getByText('Synthetic Stalker')).toBeVisible();

    // Browse Live TV and resolve Stalker stream via create_link
    await page.locator('nav button[data-route="live"]').click();
    const channelList = page.getByTestId('virtualized-channel-list');
    await expect(channelList.getByText('Stalker One HD')).toBeVisible();
    await channelList.getByText('Stalker One HD').click();

    await expect(page.getByTestId('player-stage')).toBeVisible();
    await expect(page.getByTestId('native-hwnd-dock')).toBeVisible();

    const calls = await page.evaluate(() =>
        (
            window as unknown as {
                __SV_E2E__: {
                    getIpcCalls: () => Array<{ cmd: string; args: Record<string, unknown> }>;
                };
            }
        ).__SV_E2E__.getIpcCalls()
    );
    expect(calls.some((c) => c.cmd === 'stalker_create_link')).toBe(true);
    expect(calls.some((c) => c.cmd === 'mpv_load_stream')).toBe(true);
});
