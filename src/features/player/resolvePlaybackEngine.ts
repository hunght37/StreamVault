import type { ActiveVideoEngine, PlaybackTarget, Settings } from '../../types';

export type ResolvedPlaybackEngine = ActiveVideoEngine | 'external';

export function isClearKeyTarget(target: PlaybackTarget): boolean {
    const license = target.drm?.licenseType?.trim().toLowerCase() ?? '';
    if (license === 'clearkey' || license === 'org.w3.clearkey') {
        return true;
    }
    const isMpd = /\.mpd(\?|$)/iu.test(target.streamUrl);
    if (
        isMpd &&
        target.drm &&
        (target.drm.supported ||
            (target.drm.clearKeys &&
                Object.keys(target.drm.clearKeys).length > 0))
    ) {
        return true;
    }
    return false;
}

export function resolvePlaybackEngine(
    target: PlaybackTarget,
    settings: Settings,
    multiviewActive = false
): ResolvedPlaybackEngine {
    if (isClearKeyTarget(target) || (target.drm && !target.drm.supported)) {
        return 'shaka-web';
    }
    if (multiviewActive || settings.embeddedMpvFrameCopy) {
        return 'wgl-offscreen';
    }
    if (settings.player === 'shaka-web') {
        return 'shaka-web';
    }
    if (settings.player === 'mpv') {
        return settings.mpvPlayerPath.trim().length > 0
            ? 'external'
            : 'native-hwnd';
    }
    if (settings.player === 'vlc') {
        return settings.vlcPlayerPath.trim().length > 0
            ? 'external'
            : 'native-hwnd';
    }
    return 'native-hwnd';
}
