import { useEffect } from 'react';
import { useParentalStore, useSettingsStore } from '../state';

/**
 * Tracks user activity (`pointerdown`, `keydown`) and automatically calls
 * `lockNow()` after `parentalLockRelockMinutes` of inactivity while unlocked.
 */
export function useParentalRelock(): void {
    const status = useParentalStore((s) => s.status);
    const lastActivityAt = useParentalStore((s) => s.lastActivityAt);
    const touchActivity = useParentalStore((s) => s.touchActivity);
    const lockNow = useParentalStore((s) => s.lockNow);
    const settingsLoaded = useSettingsStore((s) => s.loaded);
    const settingsRelockMinutes = useSettingsStore(
        (s) => s.settings.parentalLockRelockMinutes
    );

    const relockMinutes = settingsLoaded
        ? settingsRelockMinutes
        : status.relockMinutes !== 15
          ? status.relockMinutes
          : settingsRelockMinutes;
    const shouldTrack = status.enabled && status.unlocked && relockMinutes > 0;

    useEffect(() => {
        if (!shouldTrack || typeof window === 'undefined') {
            return;
        }

        const handleActivity = () => {
            touchActivity();
        };

        window.addEventListener('pointerdown', handleActivity, { passive: true });
        window.addEventListener('keydown', handleActivity, { passive: true });
        return () => {
            window.removeEventListener('pointerdown', handleActivity);
            window.removeEventListener('keydown', handleActivity);
        };
    }, [shouldTrack, touchActivity]);

    useEffect(() => {
        if (!shouldTrack || typeof window === 'undefined') {
            return;
        }

        const timeoutMs = relockMinutes * 60_000;
        const elapsed = Date.now() - lastActivityAt;
        const remainingMs = Math.max(0, timeoutMs - elapsed);

        const timer = window.setTimeout(() => {
            const latest = useParentalStore.getState();
            if (latest.status.enabled && latest.status.unlocked) {
                void latest.lockNow().catch(() => {
                    // Keep UI stable if backend lock fails transiently
                });
            }
        }, remainingMs);

        return () => window.clearTimeout(timer);
    }, [shouldTrack, relockMinutes, lastActivityAt, lockNow]);
}
