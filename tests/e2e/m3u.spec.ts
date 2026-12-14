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

test('import M3U URL and text, browse live channels, toggle favorite, and global FTS5-folded search', async ({
    page,
}) => {
    await installTauriShim(page, { mockBaseUrl: mocks.baseUrl });
    await page.goto('/');

    // 1. Go to Sources and import M3U via URL
    await page.locator('nav button[data-route="sources"]').click();
    await page.getByRole('button', { name: 'Add M3U' }).first().click();

    const dialog = page.getByRole('dialog');
    await expect(dialog).toBeVisible();
    await dialog.getByPlaceholder('Untitled source').fill('Synthetic M3U URL');
    await dialog
        .getByPlaceholder('https://example.invalid/playlist.m3u8')
        .fill(mocks.m3uUrl);
    await dialog.getByRole('button', { name: 'Add M3U' }).click();
    await expect(dialog).toBeHidden();
    await expect(page.getByRole('main').getByText('Synthetic M3U URL')).toBeVisible();

    // 2. Also import an M3U playlist via Raw M3U text
    await page.getByRole('button', { name: 'Add M3U' }).first().click();
    await dialog.getByRole('radio', { name: 'Raw M3U text' }).click();
    await dialog.getByPlaceholder('Untitled source').fill('Inline Text M3U');
    await dialog.getByPlaceholder('#EXTM3U').fill(
        [
            '#EXTM3U',
            '#EXTINF:-1 group-title="Documentary",Meridian Text Channel',
            mocks.liveHlsUrl,
        ].join('\n')
    );
    await dialog.getByRole('button', { name: 'Add M3U' }).click();
    await expect(dialog).toBeHidden();
    await expect(page.getByRole('main').getByText('Inline Text M3U')).toBeVisible();

    // 3. Select the URL source to browse Live channels
    await page.getByRole('button', { name: /Synthetic M3U URL/i }).click();
    const channelList = page.getByTestId('virtualized-channel-list');
    await expect(channelList.getByText('Aurora News HD')).toBeVisible();
    await expect(channelList.getByText('Atlas Sports 1')).toBeVisible();
    await expect(channelList.getByText('Bosphorus İnşaat TV')).toBeVisible();

    // 4. Toggle favorite on Aurora News HD and verify in Favorites category
    const auroraRow = channelList
        .locator('[data-compact]')
        .filter({ hasText: 'Aurora News HD' });
    await auroraRow.getByRole('button', { name: 'Add to favorites' }).click();
    await expect(
        auroraRow.getByRole('button', { name: 'Remove from favorites' })
    ).toHaveAttribute('aria-pressed', 'true');

    await page
        .getByRole('complementary', { name: 'Groups' })
        .getByRole('button', { name: /Favorites/i })
        .click();
    await expect(channelList.getByText('Aurora News HD')).toBeVisible();
    await expect(channelList.getByText('Atlas Sports 1')).toBeHidden();

    // 5. Global Search with Turkish İ diacritic folding ('inşaat' matches 'Bosphorus İnşaat TV')
    await page.locator('nav button[data-route="search"]').click();
    const searchInput = page.getByRole('searchbox', {
        name: 'Search all sources…',
    });
    await searchInput.fill('inşaat');
    await expect(page.getByText('Bosphorus İnşaat TV')).toBeVisible();
});
