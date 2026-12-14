import type {
    ParentalStatus,
    RemoteControlStatus,
    RemoteControlStatusUpdate,
    RemoteServerState,
    Settings,
} from '../types';
import { tauriInvoke } from './core';

export const getSettings = (): Promise<Settings> =>
    tauriInvoke<Settings>('get_settings');

export const updateSettings = (settings: Settings): Promise<Settings> =>
    tauriInvoke<Settings>('update_settings', { settings });

export const setParentalPin = (
    pin: string,
    currentPin?: string
): Promise<void> => tauriInvoke<void>('set_parental_pin', { pin, currentPin });

export const verifyParentalPin = (pin: string): Promise<boolean> =>
    tauriInvoke<boolean>('verify_parental_pin', { pin });

export const lockParental = (): Promise<ParentalStatus> =>
    tauriInvoke<ParentalStatus>('lock_parental');

export const getParentalStatus = (): Promise<ParentalStatus> =>
    tauriInvoke<ParentalStatus>('get_parental_status');

export const resetAppData = (): Promise<void> =>
    tauriInvoke<void>('reset_app_data');

export const remoteGetStatus = (): Promise<RemoteServerState> =>
    tauriInvoke<RemoteServerState>('remote_get_status');

export const remoteUpdateStatus = (
    update: RemoteControlStatusUpdate
): Promise<RemoteControlStatus> =>
    tauriInvoke<RemoteControlStatus>('remote_update_status', { update });

export const remoteStartServer = (port?: number): Promise<number> =>
    tauriInvoke<number>('remote_start_server', { port });

export const remoteStopServer = (): Promise<void> =>
    tauriInvoke<void>('remote_stop_server');
