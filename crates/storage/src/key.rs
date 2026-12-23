use std::fmt::Write;
use std::path::Path;

use keyring::v1::{Entry, Error as StoreError};
use zeroize::Zeroizing;

use crate::{Error, Result};

/// Random 256-bit database key.
pub struct Key(Zeroizing<[u8; 32]>);

impl Key {
    pub fn generate() -> Result<Self> {
        let mut bytes = Zeroizing::new([0; 32]);
        getrandom::fill(&mut *bytes).map_err(|e| Error::Io(e.into()))?;
        Ok(Self(bytes))
    }

    /// Reads the key from the OS credential store. Creates one only when there is no
    /// database yet; there is no plain-text fallback.
    pub fn load_or_create(database: &Path) -> Result<Self> {
        let entry = Entry::new("PixelTrail", "history-key")?;
        match entry.get_secret() {
            Ok(secret) => {
                let secret = Zeroizing::new(secret);
                let bytes = secret
                    .as_slice()
                    .try_into()
                    .map_err(|_| Error::KeyInvalid)?;
                Ok(Self(Zeroizing::new(bytes)))
            }
            Err(StoreError::NoEntry) if database.try_exists()? => Err(Error::KeyMissing),
            Err(StoreError::NoEntry) => {
                let key = Self::generate()?;
                entry.set_secret(&*key.0)?;
                Ok(key)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// SQLCipher raw-key syntax; skips the passphrase KDF.
    pub(crate) fn pragma_value(&self) -> Zeroizing<String> {
        let mut hex = Zeroizing::new(String::with_capacity(67));
        hex.push_str("x'");
        for b in self.0.iter() {
            let _ = write!(hex, "{b:02x}");
        }
        hex.push('\'');
        hex
    }
}
