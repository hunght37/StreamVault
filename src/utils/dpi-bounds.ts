import type { CssBounds, PhysicalBounds } from '../types';

function sanitizeFactor(value: number): number {
    return Number.isFinite(value) && value > 0 ? value : 1;
}

/**
 * Converts CSS viewport bounds (`getBoundingClientRect()`) into Win32 physical pixels
 * by scaling all four edges once (`zoomFactor * displayScaleFactor`) and rounding once,
 * preventing 1px seams at 125% / 150% / 200% Windows DPI scaling.
 * Matches `sv_mpv::bounds::bounds_to_physical`.
 */
export function boundsToPhysical(
    cssBounds: CssBounds,
    zoomFactor: number,
    displayScaleFactor: number
): PhysicalBounds {
    const scale = sanitizeFactor(zoomFactor) * sanitizeFactor(displayScaleFactor);
    const x = Number.isFinite(cssBounds.x) ? cssBounds.x : 0;
    const y = Number.isFinite(cssBounds.y) ? cssBounds.y : 0;
    const w = Number.isFinite(cssBounds.width) && cssBounds.width > 0 ? cssBounds.width : 0;
    const h = Number.isFinite(cssBounds.height) && cssBounds.height > 0 ? cssBounds.height : 0;

    const left = Math.round(x * scale);
    const top = Math.round(y * scale);
    const right = Math.round((x + w) * scale);
    const bottom = Math.round((y + h) * scale);

    return {
        x: left,
        y: top,
        width: Math.max(1, right - left),
        height: Math.max(1, bottom - top),
    };
}
