import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { setTauriInvokeDriver } from '../../ipc/tauriBridge';
import { usePlayerStore } from '../../state';
import { DialogShell } from './DialogShell';
import { Menu } from './Menu';

describe('DialogShell NativeHwnd Z-order safety', () => {
    beforeEach(() => {
        usePlayerStore.getState().clearSession();
    });

    it('calls mpv_set_hidden(true) on open and mpv_set_hidden(false) on close when NativeHwnd is active', async () => {
        const invokeMock = vi.fn().mockResolvedValue(undefined);
        setTauriInvokeDriver({ invoke: invokeMock });
        usePlayerStore.getState().setActiveSession('native-hwnd', 'hwnd-1');

        const onClose = vi.fn();
        const { rerender, unmount } = render(
            <DialogShell open={true} onClose={onClose} title="Settings">
                <p>Dialog content</p>
            </DialogShell>
        );

        expect(screen.getByRole('dialog')).toBeInTheDocument();
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith('mpv_set_hidden', {
                sessionId: 'hwnd-1',
                hidden: true,
            });
        });

        rerender(
            <DialogShell open={false} onClose={onClose} title="Settings">
                <p>Dialog content</p>
            </DialogShell>
        );

        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith('mpv_set_hidden', {
                sessionId: 'hwnd-1',
                hidden: false,
            });
        });
        unmount();
    });

    it('keeps NativeHwnd hidden while a nested DialogShell or Menu remains open', async () => {
        const invokeMock = vi.fn().mockResolvedValue(undefined);
        setTauriInvokeDriver({ invoke: invokeMock });
        usePlayerStore.getState().setActiveSession('native-hwnd', 'hwnd-2');

        const { unmount } = render(
            <div>
                <DialogShell open={true} onClose={() => {}} title="Outer">
                    <Menu
                        trigger={(props) => (
                            <button type="button" {...props}>
                                Actions
                            </button>
                        )}
                        items={[{ id: 'one', label: 'Action', onSelect: () => {} }]}
                    />
                </DialogShell>
            </div>
        );

        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith('mpv_set_hidden', {
                sessionId: 'hwnd-2',
                hidden: true,
            });
        });

        fireEvent.click(screen.getByRole('button', { name: 'Actions' }));
        expect(screen.getByRole('menu')).toBeInTheDocument();

        // Closing the inner menu must NOT unhide NativeHwnd while outer DialogShell is still open
        fireEvent.click(screen.getByRole('menuitem', { name: 'Action' }));
        expect(invokeMock).not.toHaveBeenCalledWith('mpv_set_hidden', {
            sessionId: 'hwnd-2',
            hidden: false,
        });

        unmount();
        await waitFor(() => {
            expect(invokeMock).toHaveBeenCalledWith('mpv_set_hidden', {
                sessionId: 'hwnd-2',
                hidden: false,
            });
        });
    });

    it('does not call mpv_set_hidden when WglOffscreen is active', () => {
        const invokeMock = vi.fn().mockResolvedValue(undefined);
        setTauriInvokeDriver({ invoke: invokeMock });
        usePlayerStore.getState().setActiveSession('wgl-offscreen', 'wgl-1');

        render(
            <DialogShell open={true} onClose={() => {}} title="Info">
                <p>Body</p>
            </DialogShell>
        );

        expect(invokeMock).not.toHaveBeenCalled();
    });
});
