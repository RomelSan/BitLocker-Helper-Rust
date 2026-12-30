//! Pure command generation — the heart of the app.
//!
//! This module has no dependency on `egui`, no I/O, and no global state.
//! `generate` maps an [`Action`] plus [`Inputs`] to the exact CMD and
//! PowerShell text described in `project.md` §3–§6.

use crate::model::{Encryption, ProtectionOp, Protector};

/// Note block appended to every PowerShell password script.
/// The slightly odd wording is legacy text from the original app — keep it.
pub const PASSWORD_NOTE: &str = "\n\n# Note: Other usage.- USE ` to escape special characters like $, for example: secret$123\n# $pass = ConvertTo-SecureString \"secret`$123\" -AsPlainText -Force";

/// A command the user can build.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Action {
    #[default]
    GeneralStatus,
    UnitStatus,
    ListProtectors,
    LockVolume,
    EncryptVolume,
    AddProtector,
    RemoveProtector,
    UnlockVolume,
    DisableVolume,
    RepairVolume,
    EnableAutoUnlock,
    DisableAutoUnlock,
    ClearAutoUnlockKeys,
    SuspendBitLocker,
    ResumeBitLocker,
}

impl Action {
    pub const ALL: [Action; 15] = [
        Action::GeneralStatus,
        Action::UnitStatus,
        Action::ListProtectors,
        Action::LockVolume,
        Action::EncryptVolume,
        Action::AddProtector,
        Action::RemoveProtector,
        Action::UnlockVolume,
        Action::DisableVolume,
        Action::RepairVolume,
        Action::EnableAutoUnlock,
        Action::DisableAutoUnlock,
        Action::ClearAutoUnlockKeys,
        Action::SuspendBitLocker,
        Action::ResumeBitLocker,
    ];

    /// Button label, matching the original WinForms captions.
    pub fn label(self) -> &'static str {
        match self {
            Action::GeneralStatus => "General Status",
            Action::UnitStatus => "Unit Status",
            Action::ListProtectors => "List Protectors",
            Action::LockVolume => "Lock Unit",
            Action::EncryptVolume => "Encrypt Unit",
            Action::AddProtector => "Add Protector",
            Action::RemoveProtector => "Remove Protector",
            Action::UnlockVolume => "Unlock with Protector",
            Action::DisableVolume => "Turn Off BitLocker",
            Action::RepairVolume => "Repair BitLocker Drive",
            Action::EnableAutoUnlock => "Enable Auto Unlock",
            Action::DisableAutoUnlock => "Disable Auto Unlock",
            Action::ClearAutoUnlockKeys => "Clear Saved Keys",
            Action::SuspendBitLocker => "Suspend BitLocker",
            Action::ResumeBitLocker => "Resume BitLocker",
        }
    }

    /// Destructive actions get red styling in the UI.
    pub fn is_dangerous(self) -> bool {
        matches!(self, Action::DisableVolume | Action::RepairVolume)
    }
}

/// Everything the generator needs, borrowed from the UI state.
#[derive(Clone, Copy, Debug)]
pub struct Inputs<'a> {
    pub unit: &'a str,
    pub encryption: Encryption,
    pub protector: Protector,
    pub used_space_only: bool,
    pub recovery_dir: &'a str,
    pub protector_id: &'a str,
    pub repair_output: &'a str,
}

impl Default for Inputs<'_> {
    fn default() -> Self {
        Self {
            unit: "C:",
            encryption: Encryption::XtsAes256,
            protector: Protector::RecoveryPassword,
            used_space_only: true,
            recovery_dir: "",
            protector_id: "",
            repair_output: "X:",
        }
    }
}

/// The pair of commands produced for one action.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Output {
    pub cmd: String,
    pub ps: String,
}

impl Output {
    fn new(cmd: impl Into<String>, ps: impl Into<String>) -> Self {
        Self {
            cmd: cmd.into(),
            ps: ps.into(),
        }
    }
}

/// `true` for a drive letter plus colon: `C:`, `d:`, `Z:`.
pub fn unit_is_valid(unit: &str) -> bool {
    let bytes = unit.trim().as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// Trim separators, then append exactly one backslash. Empty stays empty.
pub fn normalize_dir(path: &str) -> String {
    let trimmed = path.trim().trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("{trimmed}\\")
    }
}

fn quoted(text: &str) -> String {
    format!("\"{text}\"")
}

/// Build both command lines for `action`.
pub fn generate(action: Action, i: &Inputs<'_>) -> Output {
    let unit = i.unit.trim();

    match action {
        Action::GeneralStatus => Output::new(
            "manage-bde -status",
            "Get-BitLockerVolume | ft -AutoSize -wrap",
        ),

        Action::UnitStatus => Output::new(
            format!("manage-bde -status {unit}"),
            format!("Get-BitLockerVolume -MountPoint {unit}"),
        ),

        Action::ListProtectors => Output::new(
            format!("manage-bde -protectors -get {unit}"),
            format!(
                "Get-BitLockerVolume -MountPoint {unit} | Select-Object -ExpandProperty KeyProtector"
            ),
        ),

        Action::LockVolume => Output::new(
            format!("manage-bde -lock {unit}"),
            format!("Lock-BitLocker -MountPoint {unit}"),
        ),

        Action::EncryptVolume => encrypt(i, unit),
        Action::AddProtector => add_protector(i, unit),

        Action::RemoveProtector => {
            let id = i.protector_id.trim();
            Output::new(
                format!("manage-bde -protectors -delete {unit} -id {id}"),
                format!("Remove-BitLockerKeyProtector -MountPoint {unit} -KeyProtectorId {id}"),
            )
        }

        Action::UnlockVolume => unlock(i, unit),

        Action::DisableVolume => Output::new(
            format!("manage-bde -off {unit}"),
            format!("Disable-BitLocker -MountPoint {unit}"),
        ),

        Action::RepairVolume => {
            let out = if i.repair_output.trim().is_empty() {
                "X:"
            } else {
                i.repair_output.trim()
            };
            Output::new(
                format!("repair-bde {unit} {out} -Password"),
                "# No PowerShell equivalent. Run repair-bde from an elevated prompt.",
            )
        }

        Action::EnableAutoUnlock => Output::new(
            format!("manage-bde -autounlock -enable {unit}"),
            format!("Enable-BitLockerAutoUnlock -MountPoint {unit}"),
        ),

        // D2: the original emitted the non-existent `Disable-AutoUnlock`.
        Action::DisableAutoUnlock => Output::new(
            format!("manage-bde -autounlock -disable {unit}"),
            format!("Disable-BitLockerAutoUnlock -MountPoint {unit}"),
        ),

        // D1: `-clearallkeys` requires a drive; the original omitted it.
        Action::ClearAutoUnlockKeys => Output::new(
            format!("manage-bde -autounlock -clearallkeys {unit}"),
            "Clear-BitLockerAutoUnlock",
        ),

        Action::SuspendBitLocker => Output::new(
            format!("manage-bde -protectors -disable {unit}"),
            format!("Suspend-BitLocker -MountPoint {unit}"),
        ),

        Action::ResumeBitLocker => Output::new(
            format!("manage-bde -protectors -enable {unit}"),
            format!("Resume-BitLocker -MountPoint {unit}"),
        ),
    }
}

fn encrypt(i: &Inputs<'_>, unit: &str) -> Output {
    let enc = i.encryption.cmd_token();
    let enc_ps = i.encryption.ps_token();
    let prot = i.protector.cmd_token(ProtectionOp::Enable);
    let prot_ps = i.protector.ps_token(ProtectionOp::Enable);

    let mut cmd = format!("manage-bde -on {unit} -EncryptionMethod {enc} {prot}");
    let mut ps = format!(
        "Enable-BitLocker -MountPoint {} -EncryptionMethod {enc_ps} {prot_ps}",
        quoted(unit)
    );

    if i.protector.requires_path() {
        let dir = normalize_dir(i.recovery_dir);
        cmd.push(' ');
        cmd.push_str(&quoted(&dir));
        ps.push_str(&format!(" -RecoveryKeyPath {}", quoted(&dir)));
    }

    if i.protector == Protector::Password {
        ps = format!(
            "$pass = Read-Host \"Password\" -AsSecureString\n\
             Enable-BitLocker -MountPoint {} -EncryptionMethod {enc_ps} -PasswordProtector -Password $pass",
            quoted(unit)
        );
    }

    if i.protector == Protector::TpmAndPin {
        ps = format!(
            "$pin = Read-Host \"PIN\" -AsSecureString\n\
             Enable-BitLocker -MountPoint {} -EncryptionMethod {enc_ps} -TpmAndPinProtector -Pin $pin",
            quoted(unit)
        );
    }

    if i.used_space_only {
        cmd.push_str(" -UsedSpaceOnly");
        ps.push_str(" -UsedSpaceOnly");
    }

    if i.protector == Protector::Password {
        ps.push_str(PASSWORD_NOTE);
    }

    Output { cmd, ps }
}

fn add_protector(i: &Inputs<'_>, unit: &str) -> Output {
    let prot = i.protector.cmd_token(ProtectionOp::Enable);
    let prot_ps = i.protector.ps_token(ProtectionOp::Enable);

    let mut cmd = format!("manage-bde -protectors -add {unit} {prot}");

    let ps = match i.protector {
        Protector::Password => format!(
            "$pass = Read-Host \"Password\" -AsSecureString\n\
             Add-BitLockerKeyProtector -MountPoint {} -PasswordProtector -Password $pass{}",
            quoted(unit),
            PASSWORD_NOTE
        ),
        Protector::RecoveryKey => {
            let dir = normalize_dir(i.recovery_dir);
            cmd.push(' ');
            cmd.push_str(&quoted(&dir));
            format!(
                "Add-BitLockerKeyProtector -MountPoint {} -RecoveryKeyProtector -RecoveryKeyPath {}",
                quoted(unit),
                quoted(&dir)
            )
        }
        Protector::RecoveryPassword => format!(
            "Add-BitLockerKeyProtector -MountPoint {} {prot_ps}",
            quoted(unit)
        ),
        Protector::TpmAndPin => format!(
            "$pin = Read-Host \"PIN\" -AsSecureString\n\
             Add-BitLockerKeyProtector -MountPoint {} -TpmAndPinProtector -Pin $pin",
            quoted(unit)
        ),
    };

    Output { cmd, ps }
}

fn unlock(i: &Inputs<'_>, unit: &str) -> Output {
    if !i.protector.supports_unlock() {
        return Output::new(
            "rem TPM and PIN cannot be used to unlock a volume. Choose Password, Recovery Password, or Recovery Key.",
            "# TPM and PIN cannot be used to unlock a volume. Choose Password, Recovery Password, or Recovery Key.",
        );
    }

    let prot = i.protector.cmd_token(ProtectionOp::Unlock);
    let prot_ps = i.protector.ps_token(ProtectionOp::Unlock);

    let mut cmd = format!("manage-bde -unlock {unit} {prot}");

    let ps = match i.protector {
        Protector::Password => format!(
            "$pass = Read-Host \"Password\" -AsSecureString\n\
             Unlock-BitLocker -MountPoint {} -Password $pass{}",
            quoted(unit),
            PASSWORD_NOTE
        ),
        Protector::RecoveryKey => {
            let dir = normalize_dir(i.recovery_dir);
            cmd.push(' ');
            cmd.push_str(&quoted(&dir));
            format!(
                "Unlock-BitLocker -MountPoint {} -RecoveryKeyPath {}",
                quoted(unit),
                quoted(&dir)
            )
        }
        Protector::RecoveryPassword => format!(
            "Unlock-BitLocker -MountPoint {} {prot_ps} <RecoveryPassword Here>",
            quoted(unit)
        ),
        Protector::TpmAndPin => unreachable!("handled by the supports_unlock guard"),
    };

    Output { cmd, ps }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_validation() {
        assert!(unit_is_valid("C:"));
        assert!(unit_is_valid(" d: "));
        assert!(!unit_is_valid(""));
        assert!(!unit_is_valid("C"));
        assert!(!unit_is_valid("C:\\"));
        assert!(!unit_is_valid("1:"));
    }

    #[test]
    fn path_normalization() {
        assert_eq!(normalize_dir("D:\\Recovery"), "D:\\Recovery\\");
        assert_eq!(normalize_dir("D:\\Recovery\\"), "D:\\Recovery\\");
        assert_eq!(normalize_dir("D:\\Recovery/"), "D:\\Recovery\\");
        assert_eq!(normalize_dir("  "), "");
    }
}
