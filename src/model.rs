//! Domain enums and the token tables from `project.md` §4.
//!
//! Nothing here formats whole commands; it only maps UI choices to the exact
//! switch spellings used by `manage-bde` and the BitLocker PowerShell module.

/// BitLocker encryption method.
///
/// `manage-bde` uses snake_case tokens, PowerShell uses PascalCase.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Encryption {
    Aes128,
    Aes256,
    XtsAes128,
    #[default]
    XtsAes256,
}

impl Encryption {
    pub const ALL: [Encryption; 4] = [
        Encryption::Aes128,
        Encryption::Aes256,
        Encryption::XtsAes128,
        Encryption::XtsAes256,
    ];

    /// Text shown in the UI.
    pub fn label(self) -> &'static str {
        match self {
            Encryption::Aes128 => "AES 128",
            Encryption::Aes256 => "AES 256",
            Encryption::XtsAes128 => "XTS AES 128",
            Encryption::XtsAes256 => "XTS AES 256",
        }
    }

    /// `manage-bde -encryptionmethod` token.
    pub fn cmd_token(self) -> &'static str {
        match self {
            Encryption::Aes128 => "aes128",
            Encryption::Aes256 => "aes256",
            Encryption::XtsAes128 => "xts_aes128",
            Encryption::XtsAes256 => "xts_aes256",
        }
    }

    /// `Enable-BitLocker -EncryptionMethod` token.
    pub fn ps_token(self) -> &'static str {
        match self {
            Encryption::Aes128 => "Aes128",
            Encryption::Aes256 => "Aes256",
            Encryption::XtsAes128 => "XtsAes128",
            Encryption::XtsAes256 => "XtsAes256",
        }
    }

    pub fn tooltip(self) -> &'static str {
        match self {
            Encryption::Aes128 | Encryption::XtsAes128 => {
                "128-bit keys: fine, and faster than 256-bit."
            }
            Encryption::Aes256 | Encryption::XtsAes256 => "256-bit keys: stronger than 128-bit.",
        }
    }
}

/// Which family of switches to emit. Encrypt/Add use protector-type switches,
/// Unlock uses credential switches (see `project.md` §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionOp {
    /// `manage-bde -on` / `-protectors -add` / `Enable-BitLocker` / `Add-BitLockerKeyProtector`
    Enable,
    /// `manage-bde -unlock` / `Unlock-BitLocker`
    Unlock,
}

/// BitLocker key protector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Protector {
    #[default]
    Password,
    RecoveryPassword,
    RecoveryKey,
}

impl Protector {
    pub const ALL: [Protector; 3] = [
        Protector::Password,
        Protector::RecoveryPassword,
        Protector::RecoveryKey,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Protector::Password => "Password",
            Protector::RecoveryPassword => "Recovery Password",
            Protector::RecoveryKey => "Recovery Key",
        }
    }

    /// `manage-bde` switch for the given operation.
    pub fn cmd_token(self, op: ProtectionOp) -> &'static str {
        match (self, op) {
            (Protector::Password, ProtectionOp::Enable) => "-password",
            (Protector::Password, ProtectionOp::Unlock) => "-Password",
            (Protector::RecoveryPassword, ProtectionOp::Enable) => "-recoverypassword",
            (Protector::RecoveryPassword, ProtectionOp::Unlock) => "-RecoveryPassword",
            (Protector::RecoveryKey, ProtectionOp::Enable) => "-recoverykey",
            (Protector::RecoveryKey, ProtectionOp::Unlock) => "-RecoveryKey",
        }
    }

    /// PowerShell parameter for the given operation.
    pub fn ps_token(self, op: ProtectionOp) -> &'static str {
        match (self, op) {
            (Protector::Password, ProtectionOp::Enable) => "-PasswordProtector",
            (Protector::Password, ProtectionOp::Unlock) => "-Password",
            (Protector::RecoveryPassword, ProtectionOp::Enable) => "-RecoveryPasswordProtector",
            (Protector::RecoveryPassword, ProtectionOp::Unlock) => "-RecoveryPassword",
            (Protector::RecoveryKey, ProtectionOp::Enable) => "-RecoveryKeyProtector",
            (Protector::RecoveryKey, ProtectionOp::Unlock) => "-RecoveryKeyPath",
        }
    }

    /// True when the protector needs the recovery-key folder path.
    pub fn requires_path(self) -> bool {
        self == Protector::RecoveryKey
    }

    pub fn tooltip(self) -> &'static str {
        match self {
            Protector::Password => "Uses a normal password.",
            Protector::RecoveryPassword => "Uses a generated 48-digit recovery password.",
            Protector::RecoveryKey => "Uses an external .BEK file stored in a folder.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encryption_tokens() {
        for e in Encryption::ALL {
            assert!(!e.label().is_empty());
            assert!(!e.cmd_token().is_empty());
            assert!(!e.ps_token().is_empty());
        }
        assert_eq!(Encryption::XtsAes256.cmd_token(), "xts_aes256");
        assert_eq!(Encryption::XtsAes256.ps_token(), "XtsAes256");
        assert_eq!(Encryption::Aes128.cmd_token(), "aes128");
        assert_eq!(Encryption::Aes128.ps_token(), "Aes128");
    }

    #[test]
    fn protector_tokens_are_context_dependent() {
        assert_eq!(
            Protector::Password.cmd_token(ProtectionOp::Enable),
            "-password"
        );
        assert_eq!(
            Protector::Password.cmd_token(ProtectionOp::Unlock),
            "-Password"
        );
        assert_eq!(
            Protector::Password.ps_token(ProtectionOp::Enable),
            "-PasswordProtector"
        );
        assert_eq!(
            Protector::Password.ps_token(ProtectionOp::Unlock),
            "-Password"
        );

        assert_eq!(
            Protector::RecoveryPassword.cmd_token(ProtectionOp::Enable),
            "-recoverypassword"
        );
        assert_eq!(
            Protector::RecoveryPassword.ps_token(ProtectionOp::Unlock),
            "-RecoveryPassword"
        );

        assert_eq!(
            Protector::RecoveryKey.cmd_token(ProtectionOp::Unlock),
            "-RecoveryKey"
        );
        assert_eq!(
            Protector::RecoveryKey.ps_token(ProtectionOp::Unlock),
            "-RecoveryKeyPath"
        );
    }
}
