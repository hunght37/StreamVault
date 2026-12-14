export const PARENTAL_LOCK_PIN_MIN_LENGTH = 4;
export const PARENTAL_LOCK_PIN_MAX_LENGTH = 8;

const PIN_HASH_VERSION = 'v1';
const PIN_HASH_ITERATIONS = 100_000;
const PIN_HASH_SALT_BYTES = 16;
const PIN_HASH_DERIVED_BITS = 256;

export function isValidParentalPin(pin: string): boolean {
    return /^\d{4,8}$/.test(pin);
}

/**
 * Hashes a 4-8 digit parental PIN with PBKDF2-SHA256 (`v1$100000$<salt_b64>$<hash_b64>`).
 * Matches `sv_core::pin_hash::hash_pin`.
 */
export async function hashParentalPin(pin: string): Promise<string> {
    if (!isValidParentalPin(pin)) {
        throw new Error('PIN must be 4 to 8 ASCII digits.');
    }
    const salt = new Uint8Array(PIN_HASH_SALT_BYTES);
    crypto.getRandomValues(salt);
    const derived = await derivePinBits(pin, salt, PIN_HASH_ITERATIONS, PIN_HASH_DERIVED_BITS);
    return `${PIN_HASH_VERSION}$${PIN_HASH_ITERATIONS}$${bytesToBase64(salt)}$${bytesToBase64(derived)}`;
}

export async function verifyParentalPin(
    pin: string,
    storedHash: string
): Promise<boolean> {
    if (!isValidParentalPin(pin)) {
        return false;
    }
    const parts = storedHash.split('$');
    if (parts.length !== 4 || parts[0] !== PIN_HASH_VERSION) {
        return false;
    }
    const iterations = Number.parseInt(parts[1], 10);
    if (!Number.isInteger(iterations) || iterations <= 0) {
        return false;
    }
    const salt = base64ToBytes(parts[2]);
    const expected = base64ToBytes(parts[3]);
    if (!salt || !expected || salt.length === 0 || expected.length === 0) {
        return false;
    }
    const actual = await derivePinBits(pin, salt, iterations, expected.length * 8);
    return constantTimeEqual(actual, expected);
}

async function derivePinBits(
    pin: string,
    salt: Uint8Array,
    iterations: number,
    lengthBits: number
): Promise<Uint8Array> {
    const enc = new TextEncoder();
    const keyMaterial = await crypto.subtle.importKey(
        'raw',
        enc.encode(pin),
        'PBKDF2',
        false,
        ['deriveBits']
    );
    const saltCopy = new Uint8Array(salt);
    const bits = await crypto.subtle.deriveBits(
        {
            name: 'PBKDF2',
            salt: saltCopy,
            iterations,
            hash: 'SHA-256',
        },
        keyMaterial,
        lengthBits
    );
    return new Uint8Array(bits);
}

function constantTimeEqual(a: Uint8Array, b: Uint8Array): boolean {
    if (a.length !== b.length) {
        return false;
    }
    let diff = 0;
    for (let i = 0; i < a.length; i++) {
        diff |= a[i] ^ b[i];
    }
    return diff === 0;
}

function bytesToBase64(bytes: Uint8Array): string {
    let bin = '';
    for (let i = 0; i < bytes.length; i++) {
        bin += String.fromCharCode(bytes[i]);
    }
    return btoa(bin);
}

function base64ToBytes(b64: string): Uint8Array | null {
    try {
        const bin = atob(b64);
        const out = new Uint8Array(bin.length);
        for (let i = 0; i < bin.length; i++) {
            out[i] = bin.charCodeAt(i);
        }
        return out;
    } catch {
        return null;
    }
}
