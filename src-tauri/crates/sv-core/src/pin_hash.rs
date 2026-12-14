use base64::{engine::general_purpose::STANDARD, Engine};
use pbkdf2::pbkdf2_hmac;
use rand::{rngs::OsRng, RngCore};
use sha2::Sha256;

use crate::error::AppError;

pub const PARENTAL_LOCK_PIN_MIN_LENGTH: usize = 4;
pub const PARENTAL_LOCK_PIN_MAX_LENGTH: usize = 8;

const PIN_HASH_VERSION: &str = "v1";
const PIN_HASH_ITERATIONS: u32 = 100_000;
const PIN_HASH_SALT_BYTES: usize = 16;
const PIN_HASH_DERIVED_BYTES: usize = 32;

pub fn is_valid_pin(pin: &str) -> bool {
    (PARENTAL_LOCK_PIN_MIN_LENGTH..=PARENTAL_LOCK_PIN_MAX_LENGTH).contains(&pin.len())
        && pin.bytes().all(|b| b.is_ascii_digit())
}

/// Hashes a 4-8 digit parental lock PIN using salted PBKDF2-SHA256.
/// Format: `v1$100000$<salt_b64>$<hash_b64>`.
pub fn hash_pin(pin: &str) -> Result<String, AppError> {
    if !is_valid_pin(pin) {
        return Err(AppError::validation("PIN must be 4 to 8 ASCII digits."));
    }

    let mut salt = [0u8; PIN_HASH_SALT_BYTES];
    OsRng.fill_bytes(&mut salt);

    let mut derived = [0u8; PIN_HASH_DERIVED_BYTES];
    pbkdf2_hmac::<Sha256>(pin.as_bytes(), &salt, PIN_HASH_ITERATIONS, &mut derived);

    Ok(format!(
        "{PIN_HASH_VERSION}${PIN_HASH_ITERATIONS}${}${}",
        STANDARD.encode(salt),
        STANDARD.encode(derived)
    ))
}

/// Verifies a candidate PIN against a stored `v1$<iters>$<salt_b64>$<hash_b64>` string.
/// Uses constant-time equality and returns `false` on malformed inputs.
pub fn verify_pin(pin: &str, stored_hash: &str) -> bool {
    if !is_valid_pin(pin) {
        return false;
    }

    let mut parts = stored_hash.split('$');
    let Some(version) = parts.next() else {
        return false;
    };
    let Some(iter_str) = parts.next() else {
        return false;
    };
    let Some(salt_b64) = parts.next() else {
        return false;
    };
    let Some(hash_b64) = parts.next() else {
        return false;
    };
    if parts.next().is_some() || version != PIN_HASH_VERSION {
        return false;
    }

    let Ok(iterations) = iter_str.parse::<u32>() else {
        return false;
    };
    if iterations == 0 {
        return false;
    }

    let Ok(salt) = STANDARD.decode(salt_b64) else {
        return false;
    };
    let Ok(expected) = STANDARD.decode(hash_b64) else {
        return false;
    };
    if salt.is_empty() || expected.is_empty() {
        return false;
    }

    let mut actual = vec![0u8; expected.len()];
    pbkdf2_hmac::<Sha256>(pin.as_bytes(), &salt, iterations, &mut actual);
    constant_time_eq(&actual, &expected)
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&a, &b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}
