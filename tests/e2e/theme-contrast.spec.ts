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

test('switch light, dark, and high-contrast themes and verify data-theme + WCAG >= 4.5:1 contrast', async ({
    page,
}) => {
    await installTauriShim(page, { mockBaseUrl: mocks.baseUrl });
    await page.goto('/');

    await page.locator('nav button[data-route="settings"]').click();

    const themes = [
        { id: 'light', label: 'Light' },
        { id: 'dark', label: 'Dark' },
        { id: 'high-contrast', label: 'High contrast' },
    ] as const;

    for (const theme of themes) {
        await page.getByRole('radio', { name: theme.label }).click();
        await expect(page.locator('html')).toHaveAttribute(
            'data-theme',
            theme.id
        );

        const contrast = await page.evaluate(() => {
            function parseRgba(raw: string): [number, number, number, number] {
                const m =
                    /rgba?\(\s*([\d.]+)\s*,\s*([\d.]+)\s*,\s*([\d.]+)(?:\s*,\s*([\d.]+))?\s*\)/.exec(
                        raw
                    );
                if (!m) return [0, 0, 0, 0];
                return [
                    Number(m[1]),
                    Number(m[2]),
                    Number(m[3]),
                    m[4] === undefined ? 1 : Number(m[4]),
                ];
            }

            function compositeOver(
                fg: [number, number, number, number],
                bg: [number, number, number]
            ): [number, number, number] {
                const a = fg[3];
                return [
                    fg[0] * a + bg[0] * (1 - a),
                    fg[1] * a + bg[1] * (1 - a),
                    fg[2] * a + bg[2] * (1 - a),
                ];
            }

            function effectiveBg(el: Element): [number, number, number] {
                const chain: Element[] = [];
                let cur: Element | null = el;
                while (cur) {
                    chain.unshift(cur);
                    cur = cur.parentElement;
                }
                let rgb: [number, number, number] = [0, 0, 0];
                for (const node of chain) {
                    const bg = parseRgba(
                        window.getComputedStyle(node).backgroundColor
                    );
                    if (bg[3] > 0) {
                        rgb = compositeOver(bg, rgb);
                    }
                }
                return rgb;
            }

            function relLuminance([r, g, b]: [number, number, number]): number {
                const lin = (c: number) => {
                    const s = c / 255;
                    return s <= 0.03928
                        ? s / 12.92
                        : ((s + 0.055) / 1.055) ** 2.4;
                };
                return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
            }

            function contrastRatio(
                a: [number, number, number],
                b: [number, number, number]
            ): number {
                const l1 = relLuminance(a);
                const l2 = relLuminance(b);
                const lighter = Math.max(l1, l2);
                const darker = Math.min(l1, l2);
                return (lighter + 0.05) / (darker + 0.05);
            }

            const heading = document.querySelector('h1');
            if (!heading) {
                throw new Error('Missing h1');
            }
            const headingFg = parseRgba(
                window.getComputedStyle(heading).color
            );
            const headingBg = effectiveBg(heading);
            return contrastRatio(
                [headingFg[0], headingFg[1], headingFg[2]],
                headingBg
            );
        });

        expect(contrast).toBeGreaterThanOrEqual(4.5);
    }
});
