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

test('enable parental lock, lock category, verify SQLite-boundary filtering, unlock with PIN, and quick lock', async ({
    page,
}) => {
    await installTauriShim(page, { mockBaseUrl: mocks.baseUrl });
    await page.goto('/');

    // 1. Add Xtream source with Feature Films + Restricted Vault categories
    await page.locator('nav button[data-route="sources"]').click();
    await page.getByRole('button', { name: 'Add M3U' }).first().click();
    const addDialog = page.getByRole('dialog');
    await addDialog.getByRole('radio', { name: 'Xtream Codes' }).click();
    await addDialog.getByLabel('Title').fill('Parental Xtream');
    await addDialog.getByLabel('Server URL').fill(mocks.xtreamBaseUrl);
    await addDialog.getByLabel('Username').fill('demo');
    await addDialog.getByLabel('Password', { exact: true }).fill('demo');
    await addDialog.getByRole('button', { name: 'Add Xtream' }).click();
    await expect(addDialog).toBeHidden();

    // 2. Lock "Restricted Vault" category under Movies
    await page.getByRole('button', { name: 'Manage groups' }).click();
    const catDialog = page.getByRole('dialog', { name: 'Manage groups' });
    await catDialog.getByRole('radio', { name: 'Movies' }).click();
    const restrictedRow = catDialog
        .locator('span', { hasText: 'Restricted Vault' })
        .locator('..');
    await restrictedRow
        .getByRole('button', { name: 'Lock category', exact: true })
        .click();
    await catDialog.getByRole('button', { name: 'Close', exact: true }).click();
    await expect(catDialog).toBeHidden();

    // 3. Enable Parental Lock and set PIN in Settings
    await page.locator('nav button[data-route="settings"]').click();
    await page.getByRole('button', { name: 'Parental lock' }).click();
    await page.getByLabel('Enable parental lock').click();
    await page.getByRole('button', { name: 'Save changes' }).click();

    await page.getByLabel('PIN', { exact: true }).fill('1234');
    await page.getByLabel('Confirm PIN').fill('1234');
    await page.getByRole('button', { name: 'Save PIN' }).click();

    // 4. Verify locked category and its movie are filtered in Movies
    await page.locator('nav button[data-route="movies"]').click();
    await expect(page.getByText('Black Harbor')).toBeVisible();
    await expect(page.getByText('Restricted Vault')).toBeHidden();
    await expect(page.getByText('Midnight Archive')).toBeHidden();

    // 5. Unlock with PIN via TopHeader button and re-open Movies to verify fresh query
    await page.getByRole('button', { name: 'Unlock' }).first().click();
    const pinModal = page.getByRole('dialog', { name: 'Enter parental PIN' });
    await expect(pinModal).toBeVisible();
    await pinModal.getByLabel('PIN').fill('1234');
    await pinModal.getByRole('button', { name: 'Unlock' }).click();
    await expect(pinModal).toBeHidden();

    await page.locator('nav button[data-route="live"]').click();
    await page.locator('nav button[data-route="movies"]').click();
    await expect(page.getByText('Restricted Vault')).toBeVisible();
    await expect(page.getByText('Midnight Archive')).toBeVisible();

    // 6. Quick lock from TopHeader and re-open Movies to verify filtering
    await page.getByRole('button', { name: 'Lock now' }).first().click();
    await page.locator('nav button[data-route="live"]').click();
    await page.locator('nav button[data-route="movies"]').click();
    await expect(page.getByText('Black Harbor')).toBeVisible();
    await expect(page.getByText('Restricted Vault')).toBeHidden();
    await expect(page.getByText('Midnight Archive')).toBeHidden();
});
