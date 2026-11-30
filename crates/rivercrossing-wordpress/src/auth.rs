// SPDX-License-Identifier: GPL-3.0-only

//! The `WordPress` Application Password, encoded for the `Authorization` header.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use secrecy::{ExposeSecret, SecretString};
use zeroize::Zeroizing;

/// A `WordPress` login name and Application Password.
///
/// wp-admin displays an Application Password in space-separated chunks, but
/// `WordPress` compares the unspaced value, so [`BasicAuth::header_value`]
/// removes every ASCII space from the password before encoding it. The password
/// is held in a [`SecretString`], which wipes it on drop and keeps it out of
/// `Debug`, and the type has no `Clone`, so the UI never copies a credential.
pub struct BasicAuth {
    username: String,
    password: SecretString,
}

impl BasicAuth {
    /// Return the credentials for one `WordPress` user.
    ///
    /// The password is kept as given; [`BasicAuth::header_value`] removes its
    /// display spaces when it builds the header.
    #[must_use]
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            username: username.into(),
            password: SecretString::from(password.into()),
        }
    }

    /// Return `Basic base64("{username}:{password}")` in a wiping buffer.
    ///
    /// Every ASCII space is removed from the password first, so a password
    /// copied in its wp-admin chunks yields the header `WordPress` expects. The
    /// unspaced password and the joined credentials are wiped when the returned
    /// header drops too.
    #[must_use]
    pub fn header_value(&self) -> Zeroizing<String> {
        let unspaced = Zeroizing::new(self.password.expose_secret().replace(' ', ""));
        let credentials = Zeroizing::new(format!("{}:{}", self.username, unspaced.as_str()));
        Zeroizing::new(format!("Basic {}", STANDARD.encode(credentials.as_bytes())))
    }
}

/// Render the credentials with the password redacted.
///
/// A credential in a log line is a security defect, so the manual `Debug`
/// never prints the password.
impl std::fmt::Debug for BasicAuth {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("BasicAuth")
            .field("username", &self.username)
            .field("password", &"<redacted>")
            .finish()
    }
}

#[cfg(test)]
mod tests;
