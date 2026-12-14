import { describe, expect, it } from 'vitest';
import {
    extractDrmFromRaw,
    foldSearchText,
    hasInfomirMacOui,
    normalizeMacAddress,
    stripCountryPrefix,
    validateStalkerMac,
} from './index';

describe('foldSearchText', () => {
    it('folds Turkish capital dotted I and preserves precomposed letters', () => {
        expect(foldSearchText('İnşaat')).toBe('inşaat');
        expect(foldSearchText('İNŞAAT')).toBe('inşaat');
        expect(foldSearchText('Ame\u0301lie')).toBe('amélie');
        expect(foldSearchText('News HD 1080p')).toBe('news hd 1080p');
    });
});

describe('extractDrmFromRaw (#KODIPROP)', () => {
    it('parses ClearKey hex pairs, W3C JSON, and Base64URL keys', () => {
        const hexRaw = [
            '#KODIPROP:inputstream.adaptive.license_type=clearkey',
            '#KODIPROP:inputstream.adaptive.license_key=00112233-4455-6677-8899-aabbccddeeff:FFEEDDCCBBAA99887766554433221100',
        ].join('\n');
        expect(extractDrmFromRaw(hexRaw)).toEqual({
            licenseType: 'clearkey',
            supported: true,
            clearKeys: {
                '00112233445566778899aabbccddeeff':
                    'ffeeddccbbaa99887766554433221100',
            },
        });

        // Base64URL for 16 bytes (0x00..0x0f and 0x10..0x1f)
        const w3cRaw = [
            '#KODIPROP:inputstream.adaptive.license_type=org.w3.clearkey',
            '#KODIPROP:inputstream.adaptive.license_key={"keys":[{"kty":"oct","kid":"AAECAwQFBgcICQoLDA0ODw","k":"EBESExQVFhcYGRobHB0eHw"}]}',
        ].join('\n');
        expect(extractDrmFromRaw(w3cRaw)).toEqual({
            licenseType: 'org.w3.clearkey',
            supported: true,
            clearKeys: {
                '000102030405060708090a0b0c0d0e0f':
                    '101112131415161718191a1b1c1d1e1f',
            },
        });
    });

    it('marks Widevine DRM as unsupported', () => {
        const wvRaw =
            '#KODIPROP:inputstream.adaptive.drm_legacy=com.widevine.alpha|https://license.example.com';
        expect(extractDrmFromRaw(wvRaw)).toEqual({
            licenseType: 'com.widevine.alpha',
            supported: false,
        });
    });
});

describe('Stalker MAC normalization & 00:1A:79 OUI hint', () => {
    it('normalizes separators/case and detects Infomir 00:1A:79 OUI', () => {
        expect(normalizeMacAddress('00-1a-79-aa-bb-cc')).toBe(
            '00:1A:79:AA:BB:CC'
        );
        expect(normalizeMacAddress('001a.7912.3456')).toBe('00:1A:79:12:34:56');
        expect(hasInfomirMacOui('00:1a:79:01:02:03')).toBe(true);
        expect(hasInfomirMacOui('aa:bb:cc:01:02:03')).toBe(false);
        expect(validateStalkerMac('invalid-mac')).toEqual({
            valid: false,
            normalized: null,
            isInfomirOui: false,
        });
    });
});

describe('stripCountryPrefix', () => {
    it('strips country tags while leaving normal channel names intact', () => {
        expect(stripCountryPrefix('US | News One')).toBe('News One');
        expect(stripCountryPrefix('|DE| Das Erste')).toBe('Das Erste');
        expect(stripCountryPrefix('UK - BBC One')).toBe('BBC One');
        expect(stripCountryPrefix('Discovery Channel')).toBe(
            'Discovery Channel'
        );
    });
});
