//! Golden-string tests for the command matrix in `project.md` §3.
//!
//! These must not require Windows, admin rights, or a real BitLocker volume.

use bitlockerhelper::commands::{Action, Inputs, PASSWORD_NOTE, generate, unit_is_valid};
use bitlockerhelper::model::{Encryption, Protector};

const PROTECTOR_ID: &str = "{11111111-2222-3333-4444-555555555555}";

fn base<'a>() -> Inputs<'a> {
    Inputs {
        unit: "D:",
        encryption: Encryption::XtsAes256,
        protector: Protector::RecoveryPassword,
        used_space_only: true,
        recovery_dir: r"D:\Recovery",
        protector_id: PROTECTOR_ID,
        repair_output: "X:",
    }
}

fn with_protector<'a>(protector: Protector, used_space_only: bool) -> Inputs<'a> {
    Inputs {
        protector,
        used_space_only,
        ..base()
    }
}

// ---------------------------------------------------------------- status

#[test]
fn general_status() {
    let out = generate(Action::GeneralStatus, &base());
    assert_eq!(out.cmd, "manage-bde -status");
    assert_eq!(out.ps, "Get-BitLockerVolume | ft -AutoSize -wrap");
}

#[test]
fn unit_status() {
    let out = generate(Action::UnitStatus, &base());
    assert_eq!(out.cmd, "manage-bde -status D:");
    assert_eq!(out.ps, "Get-BitLockerVolume -MountPoint D:");
}

#[test]
fn list_protectors() {
    let out = generate(Action::ListProtectors, &base());
    assert_eq!(out.cmd, "manage-bde -protectors -get D:");
    assert_eq!(
        out.ps,
        "Get-BitLockerVolume -MountPoint D: | Select-Object -ExpandProperty KeyProtector"
    );
}

#[test]
fn lock_unit() {
    let out = generate(Action::LockVolume, &base());
    assert_eq!(out.cmd, "manage-bde -lock D:");
    assert_eq!(out.ps, "Lock-BitLocker -MountPoint D:");
}

#[test]
fn suspend_bitlocker() {
    let out = generate(Action::SuspendBitLocker, &base());
    assert_eq!(out.cmd, "manage-bde -protectors -disable D:");
    assert_eq!(out.ps, "Suspend-BitLocker -MountPoint D:");
}

#[test]
fn resume_bitlocker() {
    let out = generate(Action::ResumeBitLocker, &base());
    assert_eq!(out.cmd, "manage-bde -protectors -enable D:");
    assert_eq!(out.ps, "Resume-BitLocker -MountPoint D:");
}

// ---------------------------------------------------------------- encrypt

#[test]
fn encrypt_recovery_password_used_space() {
    let out = generate(
        Action::EncryptVolume,
        &with_protector(Protector::RecoveryPassword, true),
    );
    assert_eq!(
        out.cmd,
        "manage-bde -on D: -EncryptionMethod xts_aes256 -recoverypassword -UsedSpaceOnly"
    );
    assert_eq!(
        out.ps,
        "Enable-BitLocker -MountPoint \"D:\" -EncryptionMethod XtsAes256 -RecoveryPasswordProtector -UsedSpaceOnly"
    );
}

#[test]
fn encrypt_password_emits_secure_string_preamble() {
    let out = generate(
        Action::EncryptVolume,
        &with_protector(Protector::Password, false),
    );
    assert_eq!(
        out.cmd,
        "manage-bde -on D: -EncryptionMethod xts_aes256 -password"
    );
    let expected = format!(
        "$pass = Read-Host \"Password\" -AsSecureString\nEnable-BitLocker -MountPoint \"D:\" -EncryptionMethod XtsAes256 -PasswordProtector -Password $pass{}",
        PASSWORD_NOTE
    );
    assert_eq!(out.ps, expected);
    assert!(out.ps.contains("# Note: Other usage.-"));
}

#[test]
fn encrypt_password_used_space_before_note() {
    let out = generate(
        Action::EncryptVolume,
        &with_protector(Protector::Password, true),
    );
    assert!(out.cmd.ends_with(" -UsedSpaceOnly"));
    assert!(out.ps.contains("-Password $pass -UsedSpaceOnly"));
    assert!(out.ps.ends_with(PASSWORD_NOTE));
}

#[test]
fn encrypt_tpm_and_pin_used_space() {
    let out = generate(
        Action::EncryptVolume,
        &with_protector(Protector::TpmAndPin, true),
    );
    assert_eq!(
        out.cmd,
        "manage-bde -on D: -EncryptionMethod xts_aes256 -tpmandpin -UsedSpaceOnly"
    );
    assert_eq!(
        out.ps,
        "$pin = Read-Host \"PIN\" -AsSecureString\nEnable-BitLocker -MountPoint \"D:\" -EncryptionMethod XtsAes256 -TpmAndPinProtector -Pin $pin -UsedSpaceOnly"
    );
    assert!(!out.ps.contains(PASSWORD_NOTE));
}

#[test]
fn encrypt_recovery_key_uses_quoted_directory() {
    let out = generate(
        Action::EncryptVolume,
        &with_protector(Protector::RecoveryKey, true),
    );
    assert_eq!(
        out.cmd,
        "manage-bde -on D: -EncryptionMethod xts_aes256 -recoverykey \"D:\\Recovery\\\" -UsedSpaceOnly"
    );
    assert_eq!(
        out.ps,
        "Enable-BitLocker -MountPoint \"D:\" -EncryptionMethod XtsAes256 -RecoveryKeyProtector -RecoveryKeyPath \"D:\\Recovery\\\" -UsedSpaceOnly"
    );
}

#[test]
fn recovery_dir_is_normalized() {
    let variants = [r"D:\Recovery", r"D:\Recovery\", r"D:\Recovery/"];
    let outputs: Vec<_> = variants
        .iter()
        .copied()
        .map(|dir| {
            generate(
                Action::EncryptVolume,
                &Inputs {
                    recovery_dir: dir,
                    protector: Protector::RecoveryKey,
                    ..base()
                },
            )
        })
        .collect();

    for out in &outputs[1..] {
        assert_eq!(out.cmd, outputs[0].cmd);
        assert_eq!(out.ps, outputs[0].ps);
    }
    assert!(!outputs[0].cmd.contains(r"\\"));
}

// ---------------------------------------------------------- add protector

#[test]
fn add_recovery_key_protector() {
    let out = generate(
        Action::AddProtector,
        &with_protector(Protector::RecoveryKey, true),
    );
    assert_eq!(
        out.cmd,
        "manage-bde -protectors -add D: -recoverykey \"D:\\Recovery\\\""
    );
    assert_eq!(
        out.ps,
        "Add-BitLockerKeyProtector -MountPoint \"D:\" -RecoveryKeyProtector -RecoveryKeyPath \"D:\\Recovery\\\""
    );
}

#[test]
fn add_recovery_password_protector() {
    let out = generate(
        Action::AddProtector,
        &with_protector(Protector::RecoveryPassword, true),
    );
    assert_eq!(out.cmd, "manage-bde -protectors -add D: -recoverypassword");
    assert_eq!(
        out.ps,
        "Add-BitLockerKeyProtector -MountPoint \"D:\" -RecoveryPasswordProtector"
    );
}

#[test]
fn add_password_protector() {
    let out = generate(
        Action::AddProtector,
        &with_protector(Protector::Password, true),
    );
    assert_eq!(out.cmd, "manage-bde -protectors -add D: -password");
    assert!(
        out.ps
            .starts_with("$pass = Read-Host \"Password\" -AsSecureString")
    );
    assert!(out.ps.contains(
        "Add-BitLockerKeyProtector -MountPoint \"D:\" -PasswordProtector -Password $pass"
    ));
    assert!(out.ps.ends_with(PASSWORD_NOTE));
}

#[test]
fn add_tpm_and_pin_protector() {
    let out = generate(
        Action::AddProtector,
        &with_protector(Protector::TpmAndPin, true),
    );
    assert_eq!(out.cmd, "manage-bde -protectors -add D: -tpmandpin");
    assert_eq!(
        out.ps,
        "$pin = Read-Host \"PIN\" -AsSecureString\nAdd-BitLockerKeyProtector -MountPoint \"D:\" -TpmAndPinProtector -Pin $pin"
    );
}

// ------------------------------------------------------- remove protector

#[test]
fn remove_protector() {
    let out = generate(Action::RemoveProtector, &base());
    assert_eq!(
        out.cmd,
        format!("manage-bde -protectors -delete D: -id {PROTECTOR_ID}")
    );
    assert_eq!(
        out.ps,
        format!("Remove-BitLockerKeyProtector -MountPoint D: -KeyProtectorId {PROTECTOR_ID}")
    );
}

// ---------------------------------------------------------------- unlock

#[test]
fn unlock_with_recovery_password() {
    let out = generate(
        Action::UnlockVolume,
        &with_protector(Protector::RecoveryPassword, true),
    );
    assert_eq!(out.cmd, "manage-bde -unlock D: -RecoveryPassword");
    assert_eq!(
        out.ps,
        "Unlock-BitLocker -MountPoint \"D:\" -RecoveryPassword <RecoveryPassword Here>"
    );
}

#[test]
fn unlock_with_recovery_key() {
    let out = generate(
        Action::UnlockVolume,
        &with_protector(Protector::RecoveryKey, true),
    );
    assert_eq!(
        out.cmd,
        "manage-bde -unlock D: -RecoveryKey \"D:\\Recovery\\\""
    );
    assert_eq!(
        out.ps,
        "Unlock-BitLocker -MountPoint \"D:\" -RecoveryKeyPath \"D:\\Recovery\\\""
    );
}

#[test]
fn unlock_with_password() {
    let out = generate(
        Action::UnlockVolume,
        &with_protector(Protector::Password, true),
    );
    assert_eq!(out.cmd, "manage-bde -unlock D: -Password");
    assert!(
        out.ps
            .contains("Unlock-BitLocker -MountPoint \"D:\" -Password $pass")
    );
    assert!(out.ps.ends_with(PASSWORD_NOTE));
}

#[test]
fn unlock_with_tpm_and_pin_is_rejected() {
    let out = generate(
        Action::UnlockVolume,
        &with_protector(Protector::TpmAndPin, true),
    );
    assert!(out.cmd.starts_with("rem "));
    assert!(out.cmd.contains("cannot be used to unlock"));
    assert!(out.ps.starts_with("# "));
    assert!(out.ps.contains("cannot be used to unlock"));
    assert!(!out.cmd.contains("-unlock"));
    assert!(!out.ps.contains("Unlock-BitLocker"));
}

// --------------------------------------------------------------- off / repair

#[test]
fn turn_off_bitlocker() {
    let out = generate(Action::DisableVolume, &base());
    assert_eq!(out.cmd, "manage-bde -off D:");
    assert_eq!(out.ps, "Disable-BitLocker -MountPoint D:");
}

#[test]
fn repair_uses_output_volume() {
    let out = generate(Action::RepairVolume, &base());
    assert_eq!(out.cmd, "repair-bde D: X: -Password");
    assert_eq!(
        out.ps,
        "# No PowerShell equivalent. Run repair-bde from an elevated prompt."
    );
}

#[test]
fn repair_falls_back_to_x_when_output_is_empty() {
    let out = generate(
        Action::RepairVolume,
        &Inputs {
            repair_output: "",
            ..base()
        },
    );
    assert_eq!(out.cmd, "repair-bde D: X: -Password");
}

// ------------------------------------------------------------ auto-unlock

#[test]
fn enable_auto_unlock() {
    let out = generate(Action::EnableAutoUnlock, &base());
    assert_eq!(out.cmd, "manage-bde -autounlock -enable D:");
    assert_eq!(out.ps, "Enable-BitLockerAutoUnlock -MountPoint D:");
}

#[test]
fn d2_disable_auto_unlock_uses_real_cmdlet() {
    let out = generate(Action::DisableAutoUnlock, &base());
    assert_eq!(out.cmd, "manage-bde -autounlock -disable D:");
    assert_eq!(out.ps, "Disable-BitLockerAutoUnlock -MountPoint D:");
    assert!(!out.ps.contains("Disable-AutoUnlock"));
}

#[test]
fn d1_clear_saved_keys_includes_drive() {
    let out = generate(Action::ClearAutoUnlockKeys, &base());
    assert_eq!(out.cmd, "manage-bde -autounlock -clearallkeys D:");
    assert_eq!(out.ps, "Clear-BitLockerAutoUnlock");
}

// ------------------------------------------------------------- unit handling

#[test]
fn unit_is_trimmed() {
    let out = generate(
        Action::UnitStatus,
        &Inputs {
            unit: "  d:  ",
            ..base()
        },
    );
    assert_eq!(out.cmd, "manage-bde -status d:");
}

#[test]
fn empty_unit_is_reported_by_validator() {
    assert!(!unit_is_valid(""));
    assert!(!unit_is_valid("   "));
}

// ------------------------------------------------------ encryption matrix

#[test]
fn every_encryption_method_is_emitted_correctly() {
    let expected = [
        (Encryption::Aes128, "aes128", "Aes128"),
        (Encryption::Aes256, "aes256", "Aes256"),
        (Encryption::XtsAes128, "xts_aes128", "XtsAes128"),
        (Encryption::XtsAes256, "xts_aes256", "XtsAes256"),
    ];

    for (encryption, cmd_token, ps_token) in expected {
        let out = generate(
            Action::EncryptVolume,
            &Inputs {
                encryption,
                protector: Protector::RecoveryPassword,
                ..base()
            },
        );
        assert!(
            out.cmd.contains(cmd_token),
            "missing {cmd_token} in {}",
            out.cmd
        );
        assert!(
            out.ps.contains(ps_token),
            "missing {ps_token} in {}",
            out.ps
        );
    }
}

// ------------------------------------------------------- protector matrix

#[test]
fn encrypt_uses_protector_type_switches() {
    let cases = [
        (Protector::Password, "-password", "-PasswordProtector"),
        (
            Protector::RecoveryPassword,
            "-recoverypassword",
            "-RecoveryPasswordProtector",
        ),
        (
            Protector::RecoveryKey,
            "-recoverykey",
            "-RecoveryKeyProtector",
        ),
    ];

    for (protector, cmd_token, ps_token) in cases {
        let out = generate(Action::EncryptVolume, &with_protector(protector, false));
        assert!(out.cmd.contains(cmd_token), "missing {cmd_token}");
        assert!(out.ps.contains(ps_token), "missing {ps_token}");
    }
}

#[test]
fn unlock_uses_credential_switches() {
    let cases = [
        (Protector::Password, "-Password", "-Password"),
        (
            Protector::RecoveryPassword,
            "-RecoveryPassword",
            "-RecoveryPassword",
        ),
        (Protector::RecoveryKey, "-RecoveryKey", "-RecoveryKeyPath"),
    ];

    for (protector, cmd_token, ps_token) in cases {
        let out = generate(Action::UnlockVolume, &with_protector(protector, false));
        assert!(
            out.cmd.contains(cmd_token),
            "missing {cmd_token} in {}",
            out.cmd
        );
        assert!(
            out.ps.contains(ps_token),
            "missing {ps_token} in {}",
            out.ps
        );
    }
}

// ------------------------------------------------------------- invariants

#[test]
fn every_action_produces_both_outputs() {
    for action in Action::ALL {
        let out = generate(action, &base());
        assert!(!out.cmd.trim().is_empty(), "empty CMD for {action:?}");
        assert!(!out.ps.trim().is_empty(), "empty PowerShell for {action:?}");
    }
}
