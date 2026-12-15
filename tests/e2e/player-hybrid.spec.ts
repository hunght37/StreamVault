import { expect, test } from '@playwright/test';
import { startMockServers, type MockServersHandle } from './support/mock-servers';
import { installTauriShim, type RecordedIpcCall } from './support/tauri-shim';

let mocks: MockServersHandle;

test.beforeAll(async () => {
    mocks = await startMockServers();
});

test.afterAll(async () => {
    await mocks.stop();
});

test('hybrid player routing (NativeHwnd + mpv_set_hidden, WglOffscreen Multiview 2x2 audio slot, ShakaWeb ClearKey proxy)', async ({
    page,
}) => {
    await installTauriShim(page, { mockBaseUrl: mocks.baseUrl });
    await page.goto('/');

    const getIpcCalls = () =>
        page.evaluate(() =>
            (
                window as unknown as {
                    __SV_E2E__: { getIpcCalls: () => RecordedIpcCall[] };
                }
            ).__SV_E2E__.getIpcCalls()
        );

    // 1. Import standard M3U and verify NativeHwnd + mpv_set_hidden(true/false)
    await page.locator('nav button[data-route="sources"]').click();
    await page.getByRole('button', { name: 'Add M3U' }).first().click();
    const addDialog = page.getByRole('dialog');
    await addDialog
        .getByPlaceholder('https://example.invalid/playlist.m3u8')
        .fill(mocks.m3uUrl);
    await addDialog.getByRole('button', { name: 'Add M3U' }).click();
    await expect(addDialog).toBeHidden();

    await page.locator('nav button[data-route="live"]').click();
    const channelList = page.getByTestId('virtualized-channel-list');
    await channelList.getByText('Aurora News HD').click();

    await expect(page.getByTestId('player-stage')).toHaveAttribute(
        'data-engine',
        'native-hwnd'
    );
    await expect(page.getByTestId('native-hwnd-dock')).toBeVisible();

    // Verify Live player starts docked next to channel list, toggles Fullscreen, Back, Record, and Overview
    const stage = page.getByTestId('player-stage');
    await expect(stage).toHaveAttribute('data-docked', 'true');
    await expect(channelList).toBeVisible();

    await page
        .getByTestId('native-hwnd-controls')
        .getByRole('button', { name: 'Fullscreen' })
        .click();
    await expect(stage).toHaveAttribute('data-fullscreen', 'true');

    await page
        .getByTestId('native-hwnd-controls')
        .getByRole('button', { name: 'Back', exact: true })
        .click();
    await expect(stage).toHaveAttribute('data-fullscreen', 'false');
    await expect(stage).toHaveAttribute('data-docked', 'true');

    // Open Ctrl+K Command Palette over NativeHwnd -> verify mpv_set_hidden(true/false)
    await page.keyboard.press('Control+k');
    await expect(
        page.getByRole('dialog', { name: 'Command palette' })
    ).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(
        page.getByRole('dialog', { name: 'Command palette' })
    ).toBeHidden();

    // Close the fullscreen player overlay before navigating via the LeftRail
    await page
        .getByTestId('native-hwnd-controls')
        .getByRole('button', { name: 'Close' })
        .click();
    await expect(page.getByTestId('player-stage')).toBeHidden();

    const hwndCalls = await getIpcCalls();
    expect(hwndCalls.some((c) => c.cmd === 'mpv_create_hwnd_session')).toBe(true);
    const hideCalls = hwndCalls.filter((c) => c.cmd === 'mpv_set_hidden');
    expect(hideCalls.some((c) => c.args.hidden === true)).toBe(true);
    expect(hideCalls.some((c) => c.args.hidden === false)).toBe(true);

    // 2. Multiview 2x2 WglOffscreen + single-audio slot invariant
    await page.locator('nav button[data-route="multiview"]').click();
    await expect(page.getByTestId('multiview-manager')).toBeVisible();

    for (const slotNum of [1, 2]) {
        const slot = page.getByTestId(`multiview-slot-${slotNum}`);
        await slot.getByRole('button', { name: 'Add stream' }).click();
        const picker = page.getByRole('dialog');
        await picker.getByPlaceholder('Title (optional)').fill(`Cam ${slotNum}`);
        await picker.getByPlaceholder('http://...').fill(mocks.liveHlsUrl);
        await picker.getByRole('button', { name: 'Add stream' }).click();
        await expect(picker).toBeHidden();
    }

    await expect(page.getByTestId('multiview-slot-1')).toHaveAttribute(
        'data-audio-active',
        'true'
    );
    await expect(page.getByTestId('multiview-slot-2')).toHaveAttribute(
        'data-audio-active',
        'false'
    );

    // Switch audio focus to slot 2
    await page
        .getByTestId('multiview-slot-2')
        .getByRole('button', { name: 'Unmute' })
        .click();
    await expect(page.getByTestId('multiview-slot-1')).toHaveAttribute(
        'data-audio-active',
        'false'
    );
    await expect(page.getByTestId('multiview-slot-2')).toHaveAttribute(
        'data-audio-active',
        'true'
    );

    const wglCalls = await getIpcCalls();
    expect(
        wglCalls.filter((c) => c.cmd === 'mpv_create_wgl_session').length
    ).toBeGreaterThanOrEqual(2);
    expect(
        wglCalls.some(
            (c) => c.cmd === 'mpv_multiview_set_audio_slot' && c.args.slot === 2
        )
    ).toBe(true);

    // 3. ShakaWeb ClearKey proxy URL routing
    await page.locator('nav button[data-route="sources"]').click();
    await page.getByRole('button', { name: 'Add M3U' }).click();
    await addDialog.getByPlaceholder('Untitled source').fill('ClearKey Source');
    await addDialog
        .getByPlaceholder('https://example.invalid/playlist.m3u8')
        .fill(mocks.m3uClearKeyUrl);
    await addDialog.getByRole('button', { name: 'Add M3U' }).click();
    await expect(addDialog).toBeHidden();

    await page.getByRole('button', { name: /ClearKey Source/i }).click();
    await expect(channelList.getByText('ClearKey Cinema Test')).toBeVisible();
    await channelList.getByText('ClearKey Cinema Test').click();

    await expect(page.getByTestId('player-stage')).toHaveAttribute(
        'data-engine',
        'shaka-web'
    );
    await expect(page.getByTestId('shaka-clearkey-player')).toBeVisible();
    await expect(page.getByText('ClearKey EME via Shaka Web')).toBeVisible();

    await expect
        .poll(async () => {
            const calls = await getIpcCalls();
            return calls.some(
                (c) =>
                    c.cmd === 'get_shaka_proxy_url' &&
                    c.args.streamUrl === mocks.clearkeyMpdUrl
            );
        })
        .toBe(true);
});
