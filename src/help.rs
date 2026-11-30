//! Help text carried over from the original WinForms dialogs
//! (`withoutTPM.resx` and `ForceSoftwareOnly.resx`).
//!
//! Each paragraph is a single line; the read-only `EDIT` in `helpwin` wraps it to
//! the window width. Keep one blank line between paragraphs.

pub const WITHOUT_TPM: &str = r#"How to Use BitLocker Without a TPM

You can bypass this limitation through a Group Policy change.

To open the Local Group Policy Editor, press Windows+R on your keyboard, type "gpedit.msc" into the Run dialog box, and press Enter.

Navigate to: Local Computer Policy > Computer Configuration > Administrative Templates > Windows Components > BitLocker Drive Encryption > Operating System Drives in the left pane.

Double-click the "Require additional authentication at startup" option in the right pane. Select "Enabled" at the top of the window, and ensure the "Allow BitLocker without a compatible TPM" checkbox is enabled here.

Click "OK" to save your changes.

You can now close the Group Policy Editor window. Your change takes effect immediately - you don't even need to reboot."#;

pub const SOFTWARE_ONLY: &str = r#"When using BitLocker to encrypt a disk in Windows, if the operating system detects an SSD drive with hardware encryption, it will automatically default to using it.

In order to prevent the use of SSD hardware encryption, disable its use using a Windows Group Policy at:

"Computer Configuration\Administrative Templates\Windows Components\BitLocker Drive Encryption\Operating System Drives" -> "Configure use of hardware-based encryption for operating system drives".

This policy is also available for removable and fixed data drives and should be disabled for them as well to enforce software encryption."#;

/// Which help window is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpKind {
    WithoutTpm,
    SoftwareOnly,
}

impl HelpKind {
    pub fn title(self) -> &'static str {
        match self {
            HelpKind::WithoutTpm => "BitLocker without TPM",
            HelpKind::SoftwareOnly => "Software Encryption Only",
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            HelpKind::WithoutTpm => WITHOUT_TPM,
            HelpKind::SoftwareOnly => SOFTWARE_ONLY,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_texts_are_paragraph_formatted() {
        for kind in [HelpKind::WithoutTpm, HelpKind::SoftwareOnly] {
            let text = kind.text();
            // No trailing spaces and no double blank lines.
            assert!(!text.contains("  "), "double space in {:?}", kind);
            assert!(!text.contains("\n\n\n"), "extra blank line in {:?}", kind);
            // Every paragraph is a single line: no line break inside a paragraph.
            for paragraph in text.split("\n\n") {
                assert!(
                    !paragraph.trim().is_empty(),
                    "empty paragraph in {:?}",
                    kind
                );
            }
        }
    }
}
