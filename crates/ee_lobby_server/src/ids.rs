//! New server-assigned ids and secrets.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ee_lobby_api::Id;
use rand::Rng;

const ID_ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
const ID_LEN: usize = 16;

/// A new random id (16 alphanumerics, about 95 bits).
pub fn new_id() -> Id {
    let mut rng = rand::rng();
    let text: String = (0..ID_LEN).map(|_| ID_ALPHABET[rng.random_range(0..ID_ALPHABET.len())] as char).collect();
    text.parse().expect("a generated id matches the id pattern")
}

/// A new bearer secret: 32 random bytes, base64url without padding.
pub fn new_secret() -> String {
    let bytes: [u8; 32] = rand::rng().random();
    URL_SAFE_NO_PAD.encode(bytes)
}

/// What the database keeps of a secret: its SHA-256, never the secret.
pub fn secret_hash(secret: &str) -> Vec<u8> {
    use sha2::Digest;
    sha2::Sha256::digest(secret.as_bytes()).to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_valid_and_distinct() {
        let a = new_id();
        let b = new_id();
        assert_eq!(a.as_str().len(), ID_LEN);
        assert_ne!(a, b);
    }

    #[test]
    fn secrets_hash_stably() {
        let secret = new_secret();
        assert_eq!(secret.len(), 43);
        assert_eq!(secret_hash(&secret), secret_hash(&secret));
        assert_ne!(secret_hash(&secret), secret_hash(&new_secret()));
    }
}
