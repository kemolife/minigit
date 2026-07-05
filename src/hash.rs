use sha2::{Digest, Sha256};

/// Content-addressed identity: the hex SHA-256 of some bytes.
/// A newtype so a hash can never be silently swapped for a path or message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hash(String);

impl Hash {
    /// Hash arbitrary bytes — the one place the digest rule lives.
    pub fn of(bytes: &[u8]) -> Self {
        Hash(format!("{:x}", Sha256::digest(bytes)))
    }

    /// Wrap an already-computed hex string read back from disk.
    pub fn from_hex(s: &str) -> Self {
        Hash(s.to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_bytes_same_hash() {
        assert_eq!(Hash::of(b"hello"), Hash::of(b"hello"));
    }

    #[test]
    fn different_bytes_differ() {
        assert_ne!(Hash::of(b"a"), Hash::of(b"b"));
    }

    #[test]
    fn roundtrips_through_hex() {
        let h = Hash::of(b"hello");
        assert_eq!(Hash::from_hex(h.as_str()), h);
    }
}
