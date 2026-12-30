# BitLocker Helper — Project Reference

> **Read this file before touching any code.**
> It is the single source of truth for behaviour, strings, and architecture.
> If code and this document disagree, the document wins until it is deliberately updated.

---

## 1. What this is

**BitLocker Helper is a command builder, not a BitLocker controller.**

The user selects a volume, an encryption method, and a key protector, and the app writes two
paste-ready command lines:

- one for **Command Prompt** using `manage-bde`
- one for **PowerShell** using the `BitLocker` module cmdlets

The user copies the text and runs it themselves in an **elevated** prompt.

The app **never**:

- executes `manage-bde`, PowerShell, or any child process
- requests elevation / UAC
- reads or writes disk, volume, TPM, or registry state
- stores, transmits, or logs passwords or recovery keys

It is a text formatter with a GUI. Everything else is UI.

### Status

| | |
|---|---|
| This repository | Rust + raw Win32 (`windows-sys`), target `x86_64-pc-windows-gnu` |
| Original | C# / .NET Framework 4.7 / WinForms, version **1.0.7**, by Romel Vera |
| Original license | MIT (`2019 - BitLocker Helper/LICENSE.md`) |
| Original source | preserved read-only in `2019 - BitLocker Helper/` — **do not modify it** |
| Upstream | https://github.com/RomelSan/BitLocker-Helper |

The C# original is kept only as behavioural reference. All new work happens in `src/`.

---

## 2. Domain primer (minimum needed to change the code)

- **Unit** — a drive letter with a colon, e.g. `C:`, `D:`. Not a path, not `C:\`.
- **Encryption method** — `AES 128`, `AES 256`, `XTS AES 128`, `XTS AES 256`.
  `manage-bde` and PowerShell spell these differently (see §4).
- **Key protector** — how a volume gets unlocked. The app supports four:
  - *Password* — a user-chosen password.
  - *Recovery Password* — a generated 48-digit numeric password.
  - *Recovery Key* — a `.BEK` file stored in a folder.
  - *TPM and PIN* — the TPM plus a user-supplied PIN, for the OS volume only.
- **Used space only** — encrypt only the occupied sectors. Much faster; free space stays
  unencrypted until written. Valid in both CLIs (`-usedspaceonly` / `-UsedSpaceOnly`).
- **Recovery Key Path** — in every context this app emits, a **directory**, not a file.
  `manage-bde -recoverykey <dir>`, `Enable-BitLocker -RecoveryKeyPath <dir>`,
  `Unlock-BitLocker -RecoveryKeyPath <dir>` (docs: "path to a folder where recovery keys are stored").
- **Auto-unlock** — automatically unlock a data volume when the OS volume is unlocked.
  Keys are stored on the OS volume, so "clear all keys" targets the **OS** volume.

Elevation is only required when the *user* runs the generated command. The app itself is
unprivileged and must stay that way.

---

## 3. The command matrix

This is the contract. Every action produces **exactly two** outputs: `cmd` and `ps`.

Placeholders used below:

| Placeholder | Meaning |
|---|---|
| `{unit}` | unit text, e.g. `D:` (no quoting unless shown) |
| `{path}` | recovery-key **directory**, normalized to exactly one trailing `\` |
| `{id}` | protector ID, e.g. `{12345678-1234-1234-1234-123456789012}` |
| `{enc}` / `{enc_ps}` | encryption token, CMD / PowerShell form (§4) |
| `{prot}` / `{prot_ps}` | protector token for the current operation (§4) |
| `{out}` | repair output volume, default `X:` |

| # | Action | UI label | CMD output | PowerShell output |
|---|---|---|---|---|
| 1 | `GeneralStatus` | General Status | `manage-bde -status` | `Get-BitLockerVolume \| ft -AutoSize -wrap` |
| 2 | `UnitStatus` | Unit Status | `manage-bde -status {unit}` | `Get-BitLockerVolume -MountPoint {unit}` |
| 3 | `ListProtectors` | List Protectors | `manage-bde -protectors -get {unit}` | `Get-BitLockerVolume -MountPoint {unit} \| Select-Object -ExpandProperty KeyProtector` |
| 4 | `LockVolume` | Lock Unit | `manage-bde -lock {unit}` | `Lock-BitLocker -MountPoint {unit}` |
| 5 | `EncryptVolume` | Encrypt Unit | see §3.1 | see §3.1 |
| 6 | `AddProtector` | Add Protector | see §3.2 | see §3.2 |
| 7 | `RemoveProtector` | Remove Protector | `manage-bde -protectors -delete {unit} -id {id}` | `Remove-BitLockerKeyProtector -MountPoint {unit} -KeyProtectorId {id}` |
| 8 | `UnlockVolume` | Unlock with Protector | see §3.3 | see §3.3 |
| 9 | `DisableVolume` | Turn Off BitLocker | `manage-bde -off {unit}` | `Disable-BitLocker -MountPoint {unit}` |
| 10 | `RepairVolume` | Repair BitLocker Drive | `repair-bde {unit} {out} -Password` | `# No PowerShell equivalent. Run repair-bde from an elevated prompt.` |
| 11 | `EnableAutoUnlock` | Enable Auto Unlock | `manage-bde -autounlock -enable {unit}` | `Enable-BitLockerAutoUnlock -MountPoint {unit}` |
| 12 | `DisableAutoUnlock` | Disable Auto Unlock | `manage-bde -autounlock -disable {unit}` | `Disable-BitLockerAutoUnlock -MountPoint {unit}` |
| 13 | `ClearAutoUnlockKeys` | Clear Saved Keys | `manage-bde -autounlock -clearallkeys {unit}` | `Clear-BitLockerAutoUnlock` |
| 14 | `SuspendBitLocker` | Suspend BitLocker | `manage-bde -protectors -disable {unit}` | `Suspend-BitLocker -MountPoint {unit}` |
| 15 | `ResumeBitLocker` | Resume BitLocker | `manage-bde -protectors -enable {unit}` | `Resume-BitLocker -MountPoint {unit}` |

Notes:

- #1's PowerShell output is exactly `Get-BitLockerVolume | ft -AutoSize -wrap`.
- #14/#15 use the `manage-bde -protectors -disable/-enable` switch family for
  suspend/resume. The optional `-rebootcount` parameter is intentionally not added.
- #13 clears keys on the **OS volume**; the UI must hint that `{unit}` should be the OS drive.
  `Clear-BitLockerAutoUnlock` takes no arguments (verified against Microsoft docs).
- `manage-bde` switches are case-insensitive; keep the casing shown here for readability.

### 3.1 `EncryptVolume`

```
cmd = "manage-bde -on {unit} -EncryptionMethod {enc} {prot}"
ps  = "Enable-BitLocker -MountPoint \"{unit}\" -EncryptionMethod {enc_ps} {prot_ps}"
```

Then apply, in order:

1. **Protector = Recovery Key**
   ```
   cmd += " \"{path}\""
   ps  += " -RecoveryKeyPath \"{path}\""
   ```
2. **Protector = Password** — replace `ps` with the multi-line script:
   ```
   $pass = Read-Host "Password" -AsSecureString
   Enable-BitLocker -MountPoint "{unit}" -EncryptionMethod {enc_ps} -PasswordProtector -Password $pass
   ```
   (`cmd` stays a one-liner; `manage-bde` prompts interactively.)
3. **Protector = TPM and PIN** — replace `ps` with the multi-line script:
   ```
   $pin = Read-Host "PIN" -AsSecureString
   Enable-BitLocker -MountPoint "{unit}" -EncryptionMethod {enc_ps} -TpmAndPinProtector -Pin $pin
   ```
   (`cmd` stays a one-liner with `-tpmandpin`; `manage-bde` prompts interactively.)
4. **Used space only = true** → append ` -UsedSpaceOnly` to the **last command line** of both
   `cmd` and `ps`. For the password variant that is the `Enable-BitLocker ...` line, *before*
   the note block.
5. **Protector = Password** → append the note block (§5) to `ps`.

Worked example (`D:`, XTS AES 256, Password, used-space-only on):

```
CMD: manage-bde -on D: -EncryptionMethod xts_aes256 -password -UsedSpaceOnly
PS :
$pass = Read-Host "Password" -AsSecureString
Enable-BitLocker -MountPoint "D:" -EncryptionMethod XtsAes256 -PasswordProtector -Password $pass -UsedSpaceOnly

# Note: Other usage.- USE ` to escape special characters like $, for example: secret$123
# $pass = ConvertTo-SecureString "secret`$123" -AsPlainText -Force
```

### 3.2 `AddProtector`

```
cmd = "manage-bde -protectors -add {unit} {prot}"
ps  = "Add-BitLockerKeyProtector -MountPoint \"{unit}\" {prot_ps}"
```

- **Recovery Key**
  ```
  cmd += " \"{path}\""
  ps  = "Add-BitLockerKeyProtector -MountPoint \"{unit}\" -RecoveryKeyProtector -RecoveryKeyPath \"{path}\""
  ```
- **Password** — `ps` becomes the `$pass` preamble + `Add-BitLockerKeyProtector -MountPoint "{unit}" -PasswordProtector -Password $pass` + note block.
- **TPM and PIN** — `ps` becomes the `$pin` preamble + `Add-BitLockerKeyProtector -MountPoint "{unit}" -TpmAndPinProtector -Pin $pin`.
- No `UsedSpaceOnly` here.

### 3.3 `UnlockVolume`

```
cmd = "manage-bde -unlock {unit} {prot}"
ps  = "Unlock-BitLocker -MountPoint \"{unit}\" {prot_ps} <RecoveryPassword Here>"
```

- **Recovery Password** → the literal placeholder `<RecoveryPassword Here>` stays.
- **Recovery Key**
  ```
  cmd += " \"{path}\""
  ps  = "Unlock-BitLocker -MountPoint \"{unit}\" -RecoveryKeyPath \"{path}\""
  ```
- **Password** → `ps` becomes the `$pass` preamble + `Unlock-BitLocker -MountPoint "{unit}" -Password $pass` + note block.
- **TPM and PIN** — not a valid unlock credential. Emit an explanatory `rem` line for CMD and
  an explanatory `#` comment for PowerShell, and show a UI warning instead of an invalid command.
- No `UsedSpaceOnly` here.

---

## 4. Token mappings

### Encryption

| UI label | `{enc}` (CMD) | `{enc_ps}` (PowerShell) |
|---|---|---|
| AES 256 | `aes256` | `Aes256` |
| AES 128 | `aes128` | `Aes128` |
| XTS AES 256 | `xts_aes256` | `XtsAes256` |
| XTS AES 128 | `xts_aes128` | `XtsAes128` |

> Microsoft's `manage-bde -on` reference table lists only `aes128`/`aes256` (plus `*_diffuser`).
> XTS tokens work on Windows 10/11 in practice. If a user reports a rejection, the fix is a
> one-line change in `model.rs` — **do not** silently drop XTS options.

### Protector — context dependent

This is the easiest thing to get wrong. `Encrypt`/`Add` use *protector-type* switches;
`Unlock` uses *credential* switches.

| UI label | Encrypt / Add — `{prot}` | Encrypt / Add — `{prot_ps}` | Unlock — `{prot}` | Unlock — `{prot_ps}` |
|---|---|---|---|---|
| Password | `-password` | `-PasswordProtector` | `-Password` | `-Password` |
| Recovery Password | `-recoverypassword` | `-RecoveryPasswordProtector` | `-RecoveryPassword` | `-RecoveryPassword` |
| Recovery Key | `-recoverykey` | `-RecoveryKeyProtector` | `-RecoveryKey` | `-RecoveryKeyPath` |
| TPM and PIN | `-tpmandpin` | `-TpmAndPinProtector` | — (unsupported) | — (unsupported) |

Model this as `Protector::cmd_token(op: ProtectionOp)` / `Protector::ps_token(op: ProtectionOp)`
with `enum ProtectionOp { Enable, Unlock }`. The token methods return `""` for unsupported
combinations; `Protector::supports_unlock()` guards the Unlock path. Never build these strings
in UI code.

---

## 5. The password note block

Appended verbatim after every PowerShell password script (encrypt, add, unlock):

```
\n\n# Note: Other usage.- USE ` to escape special characters like $, for example: secret$123
# $pass = ConvertTo-SecureString "secret`$123" -AsPlainText -Force
```

In Rust, store it as a single `const PASSWORD_NOTE: &str` in `commands.rs`. Do not retype it.
Keep the odd wording (`Other usage.-`) — it is intentional legacy text.
This note applies only to the Password protector; TPM and PIN uses `$pin` and does not append it.

---

## 6. Path handling

The recovery-key directory is normalized before use:

1. trim whitespace
2. drop trailing `\` and `/`
3. append exactly one `\`

So `D:\Secret`, `D:\Secret\`, and `D:\Secret/` all emit `D:\Secret\`.
Never emit a double separator. Never convert to forward slashes.

The value is always wrapped in double quotes in the emitted command.

---

## 7. UI specification

Native Win32 controls: `EDIT`, `BUTTON`, `COMBOBOX`, `STATIC`, arranged by a single
`layout()` function. No custom painting, no owner-draw, no HTML/GPU rendering.

```
┌ BitLocker Helper                                  [_][□][X] ┐
│ File  Help                                                  │
├───────────────────────────────┬─────────────────────────────┤
│ BitLocker Helper                                            │
├───────────────────────────────┴─────────────────────────────┤
│ Volume                        │ CMD              [ Copy ]   │
│   Unit        [D:]  ok        │ ┌─────────────────────────┐ │
│   Encryption  [XTS AES 256 ▾] │ │ manage-bde -on D: ...   │ │
│   Protector   [Password    ▾] │ └─────────────────────────┘ │
│   Path        [D:\Recovery  ] │ PowerShell  [Copy both][Copy]│
│   [ ] Used space only         │ ┌─────────────────────────┐ │
│                               │ │ Enable-BitLocker ...    │ │
│ Details                       │ │                         │ │
│   Protector ID [{...}       ] │ └─────────────────────────┘ │
│   Repair output [X:]          │ ! warnings appear here      │
│                               │                             │
│ Actions                       │                             │
│  Status                       │                             │
│   [General Status][Unit Status]                             │
│   [List Protectors]                                         │
│  Protectors                                                 │
│   [Encrypt Unit  ][Add Protector ]                          │
│   [Remove Protector][Unlock with Protector]                 │
│  Auto-unlock                                                │
│   [Enable Auto Unlock][Disable Auto Unlock]                 │
│   [Clear Saved Keys]                                        │
│  Volume                                                     │
│   [Lock Unit][Suspend BitLocker]                            │
│   [Resume BitLocker][Turn Off BitLocker]                    │
│   [Repair BitLocker Drive]                                  │
├─────────────────────────────────────────────────────────────┤
│ Showing: Encrypt Unit - preview updates as you type.        │
└─────────────────────────────────────────────────────────────┘
```

Requirements:

- **Live preview.** Every input notification (`EN_CHANGE`, `CBN_SELCHANGE`,
  `BN_CLICKED`) calls `refresh()`, which regenerates both outputs. The strings are
  never cached, so they cannot go stale (divergence D4).
- **App title**: the window caption and a bold in-app heading both read
  `BitLocker Helper`. The heading uses a bold copy of the UI font and scales with zoom.
- **Protector options** (in order): Password, Recovery Password, Recovery Key, TPM and PIN.
- **Two read-only multiline `EDIT`s** (CMD, PowerShell) with per-box Copy buttons and a
  "Copy both". Monospace font (Consolas 9pt). CRLF line breaks are inserted by
  `controls::set_multiline`.
- **Validation badge** on the Unit field: `ok` (green) when `^[A-Za-z]:$`, otherwise
  `needs a drive letter` (amber). Driven by `WM_CTLCOLORSTATIC`.
- **Conditional Path field**: `EnableWindow` only when `Protector::RecoveryKey`.
- **Used space only**: checkbox, default **on** (matches original).
- **Colors**: only the unit badge and warnings are colored. Native push buttons are not
  tinted — the original's green/red buttons were dropped for a native look.
- **Menu bar**: `File > Exit`; `View > Increase font size`, `Decrease font size`,
  `Reset font size`; `Help > BitLocker without TPM`, `Software encryption only`,
  `Website`, `About`.
- **Font size / zoom**: `zoom` multiplies the 9 pt base font (default **1.75** → 15.75 pt),
  range 1.0–4.0 in 0.25 steps. Layout grows more slowly than the text
  (`layout_factor = 0.6 + 0.4*zoom`, i.e. 1.3x at the default) so the window stays usable
  on 1080p. Changing the zoom recreates all fonts, re-sends `WM_SETFONT` to every control,
  reflows, and grows the window up to the work area (`SPI_GETWORKAREA`).
- **Startup**: the window is shown with `SW_SHOWMAXIMIZED`. `resize_to_fit` still sets a
  sensible restore size, so un-maximizing gives the fitted window.
- **Resizable**: two columns; the left column is fixed at 380 × layout factor, the right
  expands. Minimum client size 860×760 × layout factor. All coordinates derive from
  `GetDpiForWindow()/96` and the zoom.
- **Help windows**: modeless child windows of class `BitLockerHelp`, each a read-only
  `EDIT` with the text from `help.rs`. They share the application icon
  (`LoadIconW(hInstance, MAKEINTRESOURCE(1))` set on the window class) and use the same
  9 pt × zoom font as the main window, so the help text is noticeably larger than the old
  system font. The help strings are stored as **paragraphs**: one line per paragraph,
  separated by a blank line, and the `EDIT` wraps them to the window width — never break a
  sentence across lines by hand. One window per topic; re-opening focuses it.
- **Status strip**: a `STATIC` at the bottom showing the current action or "Copied ...".
- **Persistence**: none. Do not add a settings file unless asked.
- **Tooltips**: not implemented yet (would need `TOOLTIPS_CLASSW` + `TTM_ADDTOOLW`).
  The tooltip wording in §10 is still the reference if they are added.

---

## 8. Divergences from the C# original (intentional)

The rewrite fixes bugs. Do not "restore fidelity" by reintroducing these.

| # | Original behaviour | This project | Reason |
|---|---|---|---|
| D1 | `manage-bde -autounlock -clearallkeys` (no drive) | `... -clearallkeys {unit}` | `<drive>` is mandatory |
| D2 | `Disable-AutoUnlock -MountPoint` | `Disable-BitLockerAutoUnlock -MountPoint` | `Disable-AutoUnlock` does not exist |
| D3 | `Disable-Bitlocker` | `Disable-BitLocker` | casing only, cosmetic |
| D4 | Output only updates on button click | live preview | stale output misleads users |
| D5 | `try { unit = textBox.Text } catch { unit = "C:" }` dead code | real validation + warning | empty unit produced malformed commands |
| D6 | `-RecoveryKeyPath "{path}\"` may double the separator | normalized to one `\` | cosmetic correctness |
| D7 | Repair hardcodes `X:` and PS says `Not available, for now...` | `Repair output` field (default `X:`) + explanatory PS comment | usability |
| D8 | PS mount points sometimes unquoted (`Add-BitLockerKeyProtector -MountPoint D:`) | always quoted | consistency, spaces-safe |
| D9 | No copy buttons | Copy per box + "Copy both" | the app's whole purpose is copying |
| D10 | `Lock Unit` handler existed but had no button in the UI | `Volume > Lock Unit` button | the action was unreachable |

**Verified as correct in the original — do not "fix" these:**

- `manage-bde -on ... -UsedSpaceOnly` — valid switch.
- `Unlock-BitLocker -RecoveryKeyPath "<dir>\"` — valid, takes a folder.
- `Clear-BitLockerAutoUnlock` with no arguments — valid.
- `manage-bde -protectors -disable {unit}` / `manage-bde -protectors -enable {unit}` —
  valid suspend/resume switches (`Suspend-BitLocker` / `Resume-BitLocker` in PowerShell).
- `manage-bde -on ... -tpmandpin` / `manage-bde -protectors -add ... -tpmandpin` and
  `-TpmAndPinProtector -Pin $pin` — valid TPM+PIN encryption/add-protector syntax. TPM+PIN is
  not accepted by `manage-bde -unlock` or `Unlock-BitLocker`.
- `repair-bde {unit} {out} -Password` — valid (`-Password` prompts).
- `-encryptionmethod xts_aes256` — works on Win10/11 despite the docs table.

### Original quirks that are *not* reproduced

- Window was non-resizable beyond 720×480 / 850×600.
- Inputs were not persisted; `Properties/Settings.settings` was unused.
- Help dialogs were separate `Form`s with `IsAccessible` guards.
- No clipboard integration; the user selected text manually.

---

## 9. Rust architecture

```
Cargo.toml              windows-sys 0.61 only (no GUI framework)
rust-toolchain.toml     pins the gnu host toolchain
.cargo/config.toml      default target = x86_64-pc-windows-gnu
build.rs                embeds main.ico, version info and app.manifest
app.manifest            Common Controls v6 + system DPI aware + asInvoker
main.ico                application icon (loaded with LoadIconW, id 1)
src/
  main.rs               process entry, returns app::run()
  lib.rs                module list + the FFI lint allowances
  app.rs                window class, wndproc, AppState, refresh(), warnings()
  controls.rs           control ids, creation, fonts, text, clipboard
  layout.rs             DPI scaling + the single layout() function
  helpwin.rs            BitLockerHelp window class
  model.rs              Encryption, Protector, ProtectionOp + token methods
  commands.rs           Action + generate() -> Output  (pure, no Win32)
  help.rs               WITHOUT_TPM, SOFTWARE_ONLY const &str
tests/
  commands.rs           golden-string tests
```

### Win32 notes (important)

- The entry point is a plain `main()` that calls `app::run()`; there is no `WinMain`.
  `run()` registers the class, creates the window, and pumps messages.
- **State**: `Box<AppState>` passed as `lpParam`, stored in `GWLP_USERDATA` on
  `WM_NCCREATE`, recovered with `GetWindowLongPtrW`. It is detached and freed in
  `WM_DESTROY` *before* child help windows are destroyed (they message the owner back).
- **`WM_GETMINMAXINFO` arrives BEFORE `WM_NCCREATE`**, so `GWLP_USERDATA` is still null
  there. Every handler must go through `state_ref()`, which returns `None` instead of
  dereferencing null. Forgetting this aborts the process at startup with
  "null reference produced".
- **Tab / Enter**: the message loop calls `IsDialogMessageW` before
  `TranslateMessage`/`DispatchMessageW`. Without it, keyboard navigation does not work
  in a non-dialog window.
- **Control ids** are the `hMenu` argument of `CreateWindowExW`; `WM_COMMAND` reads
  `wparam & 0xFFFF` (id) and `(wparam >> 16) & 0xFFFF` (notification).
- **Action buttons** are ids `200..=214`, ordered exactly like `Action::ALL`; use
  `controls::id_for_action` / `controls::action_for_id`, never a magic number.
- **Layout** is data-driven: `layout::layout(hwnd, &Handles, scale)` is called from
  `WM_CREATE` and `WM_SIZE`. Add a control → add a handle field and one `place(...)`
  call. Never position a control from `WM_COMMAND`.
- **Re-entrancy**: `WM_SETTEXT` on an `EDIT` emits `EN_CHANGE`. The handler only reacts
  to input ids (100/104/106/107), so writing the outputs cannot recurse.
- **Dialogs**: `MessageBoxW` for About, `ShellExecuteW` for the website, a custom
  `BitLockerHelp` window for the long help texts.
- All FFI is `unsafe`; `lib.rs` allows `unsafe_op_in_unsafe_fn`,
  `clippy::missing_safety_doc` and `clippy::not_unsafe_ptr_arg_deref` because `HWND` is
  a raw pointer and every call is already inside an unsafe context.

### Hard rules

1. `commands.rs` **must not** depend on Win32 or on any UI type. It takes plain data and
   returns strings. This is what makes the matrix testable.
2. UI code never formats command strings. It calls `generate(action, &Inputs { .. })`.
3. `generate` always returns both `cmd` and `ps`. No action produces only one.
4. No process spawning, no elevation, no `Command::new`. The manifest pins `asInvoker`.
5. No secrets in state. Password text is never stored — only the literal `$pass` script.

### Core types (reference shape)

```rust
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Encryption { Aes128, Aes256, XtsAes128, XtsAes256 }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Protector { Password, RecoveryPassword, RecoveryKey }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProtectionOp { Enable, Unlock }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    GeneralStatus, UnitStatus, ListProtectors, LockVolume,
    EncryptVolume, AddProtector, RemoveProtector, UnlockVolume,
    DisableVolume, RepairVolume,
    EnableAutoUnlock, DisableAutoUnlock, ClearAutoUnlockKeys,
    SuspendBitLocker, ResumeBitLocker,
}

pub struct Inputs<'a> {
    pub unit: &'a str,
    pub encryption: Encryption,
    pub protector: Protector,
    pub used_space_only: bool,
    pub recovery_dir: &'a str,
    pub protector_id: &'a str,
    pub repair_output: &'a str,
}

pub struct Output { pub cmd: String, pub ps: String }

pub fn generate(action: Action, i: &Inputs<'_>) -> Output { /* match on action */ }
```

`AppState` (in `app.rs`) holds the `Handles` table, the two `Fonts`, the current
`Action`, the DPI `scale`, the font `zoom`, and the two help-window `HWND`s. Inputs are not
duplicated in Rust state — `refresh()` reads them from the controls with `GetWindowTextW`,
so there is no sync bug possible.

---

## 10. Original source map (for archaeology)

`2019 - BitLocker Helper/BitLocker Helper/Form1.cs`:

| Handler | Line | Action |
|---|---|---|
| `Button_status_Click` | 33 | GeneralStatus |
| `Button_statusUnit_Click` | 40 | UnitStatus |
| `Button_getProtectors_Click` | 48 | ListProtectors |
| `Button_Lock_Click` | 56 | LockVolume |
| `Button_encrypt_Click` | 64 | EncryptVolume |
| `Button_removeProtector_Click` | 168 | RemoveProtector |
| `Button_addProtector_Click` | 178 | AddProtector |
| `button_unlockProtector_Click` | 229 | UnlockVolume |
| `Button_turnOff_Click` | 280 | DisableVolume |
| `Button_repair_Click` | 288 | RepairVolume |
| `Button_enableAutoUnlock_Click` | 318 | EnableAutoUnlock |
| `Button_disableAutoUnlock_Click` | 326 | DisableAutoUnlock |
| `Button_ClearAutoKeys_Click` | 334 | ClearAutoUnlockKeys |
| `label_author_Click` | 340 | open GitHub URL |

Original tooltips worth preserving (from `Form1.Designer.cs`):

- **Lock Unit** — "Ejects the BitLocker session. So you have to enter the password again to unlock the volume or drive."
- **Protector** — "Password: Uses a normal password / Recovery Password: Uses a random 48 digit as unlocker / Recovery Key: Uses an external file as unlocker"
- **Encryption** — "256 bits should be stronger. 128 bits should be OK but faster. XTS adds a layer of protection."
- **Encrypt Unit** — "Initializes a BitLocker encrypted volume or drive."
- **Add Protector** — "Adds another form of unlocking. For example: you could have a password unlocker and a 48 digit password recovery unlocker."
- **Remove Protector** — "Remove a Protector by ID. Note: To get the protector ID you must click 'List Protectors'."
- **Used space only** — "Encrypts faster."
- **Repair** — "Repairs damaged BitLocker drive. Replace X: with a volume letter of a NEW DISK."
- **Disable Hardware Encryption** — "BitLocker enforced to use software encryption."

Help texts (verbatim, moved to `help.rs`):

- `BitLocker without TPM` — gpedit.msc → Computer Configuration → Administrative Templates →
  Windows Components → BitLocker Drive Encryption → Operating System Drives →
  "Require additional authentication at startup" → Enabled → check "Allow BitLocker without a
  compatible TPM". Takes effect immediately, no reboot.
- `Software Encryption Only` — same gpedit path → "Configure use of hardware-based encryption
  for operating system drives" → disable. Also disable it for removable and fixed data drives.

---

## 11. Build & run

### Verified toolchain

This project has been built and tested on Windows with:

| | |
|---|---|
| rustc / cargo | 1.101.0 |
| host toolchain | `stable-x86_64-pc-windows-gnu` |
| target | `x86_64-pc-windows-gnu` |
| linker | WinLibs MinGW-w64 GCC 16.2.0 (POSIX/UCRT), `x86_64-w64-mingw32-gcc` |
| GUI | `windows-sys` 0.61.2 (raw Win32) |
| release exe | ~640 KB |

> **Host toolchain matters.** Build scripts and proc-macros are compiled for the
> *host*, so on a machine without MSVC `link.exe` you must use the **gnu host
> toolchain**, not the default msvc one. This repo pins it in
> `rust-toolchain.toml`, so plain `cargo` already does the right thing.

### One-time setup

```powershell
# 1. Rust (skip if cargo is already on PATH)
winget install Rustlang.Rustup

# 2. The gnu host toolchain (needed when MSVC build tools are absent)
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal

# 3. A MinGW-w64 linker
winget install BrechtSanders.WinLibs.POSIX.UCRT
# or: winget install MSYS2.MSYS2   then  pacman -S mingw-w64-x86_64-gcc

# 4. Make sure x86_64-w64-mingw32-gcc.exe is on PATH
where.exe x86_64-w64-mingw32-gcc

# 5. Optional but recommended
rustup component add clippy rustfmt --toolchain stable-x86_64-pc-windows-gnu
```

`rustup target add x86_64-pc-windows-gnu` is only needed if you use the msvc
host; the gnu toolchain already includes that target.

### Config files

```toml
# rust-toolchain.toml — pins the gnu host toolchain for this repo
[toolchain]
channel = "stable-x86_64-pc-windows-gnu"
components = ["rustfmt", "clippy"]
```

```toml
# .cargo/config.toml
[build]
target = "x86_64-pc-windows-gnu"

[target.x86_64-pc-windows-gnu]
linker = "x86_64-w64-mingw32-gcc"
```

```toml
# Cargo.toml
[package]
name = "bitlockerhelper"
version = "0.1.0"
edition = "2024"
rust-version = "1.85"

[dependencies.windows-sys]
version = "0.61"
features = [
  "Win32_Foundation",
  "Win32_Graphics_Gdi",
  "Win32_System_DataExchange",
  "Win32_System_LibraryLoader",
  "Win32_System_Memory",
  "Win32_System_Ole",
  "Win32_System_SystemServices",
  "Win32_UI_Controls",
  "Win32_UI_HiDpi",
  "Win32_UI_Input_KeyboardAndMouse",
  "Win32_UI_Shell",
  "Win32_UI_WindowsAndMessaging",
]

[build-dependencies]
winresource = "0.1"

[profile.release]
opt-level = "s"
lto = true
strip = true
panic = "abort"
```

Adding a new Win32 API usually means adding its feature here; the compiler error
names the missing feature.

### Commands

```powershell
# dev run
cargo run

# release build
cargo build --release
#   -> target\x86_64-pc-windows-gnu\release\bitlockerhelper.exe

# quality gates
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

`rust-toolchain.toml` makes these use the gnu host toolchain automatically.
Only `x86_64-w64-mingw32-gcc` needs to be on `PATH` (the WinLibs installer adds it).

`src/main.rs` must start with:

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
```

so the release build does not open a console window.

**Resources.** `build.rs` embeds `main.ico`, `app.manifest`, `ProductName`,
`FileDescription` and `LegalCopyright` with `winresource`, which shells out to
`windres`. `main.ico` is loaded at runtime with `LoadIconW(hInstance, MAKEINTRESOURCE(1))`,
so the title bar, taskbar and Explorer all use the same icon. Verify with:

```powershell
(Get-Item .\target\x86_64-pc-windows-gnu\release\bitlockerhelper.exe).VersionInfo.FileDescription
# -> BitLocker Helper
```

`winresource` needs `windres` on `PATH` (the WinLibs package ships it).

**`app.manifest`** is required, not cosmetic: the Common Controls v6 dependency is what
gives themed combo boxes and buttons, and `dpiAware=true` keeps text crisp at 125/150 %.

**Known linker warning (harmless, verified).** WinLibs 16.2 ships
`x86_64-w64-mingw32/lib/default-manifest.o`, which binutils auto-includes. Linking our
own manifest on top produces:

```
ld.exe: .rsrc merge failure: multiple non-default manifests
```

Two `RT_MANIFEST`/id-1 entries end up in the exe, but Windows resolves the effective
manifest to **ours** (verified: `FindResourceW(.., 1, 24)` returns the document containing
`Microsoft.Windows.Common-Controls` and `dpiAware`). Treat it as link noise. The upstream
workaround is renaming `default-manifest.o` in the MinGW install, which is not required.

`src/main.rs` silences the message with `#![allow(linker_messages)]` (plus
`#![allow(unknown_lints)]` for older compilers). This mutes linker *warnings* only; a
genuine link failure is still an error and still fails the build.

---

## 12. Testing

`tests/commands.rs` holds golden-string tests, plus unit tests inside
`commands.rs`, `model.rs`, `app.rs` (warnings) and `help.rs` (paragraph formatting).
Current status: **47 tests, all passing**.

Minimum coverage:

1. Every action in §3 with default inputs (`D:`, XTS AES 256, Recovery Password, used-space on).
2. `EncryptVolume` × 4 encryption methods × 4 protectors × used-space {on, off} = 32 cases.
3. `UnlockVolume` × 3 supported protectors, plus TPM and PIN rejected with an explanatory message.
4. Path normalization: `D:\Secret`, `D:\Secret\`, `D:\Secret/` → identical output.
5. Password note block appears exactly once, byte-identical to §5.
6. Regression tests named after the divergences: `d1_clear_keys_includes_drive`,
   `d2_disable_autounlock_uses_real_cmdlet`.

Example:

```rust
#[test]
fn encrypt_xts256_recovery_password_used_space() {
    let i = Inputs {
        unit: "D:",
        encryption: Encryption::XtsAes256,
        protector: Protector::RecoveryPassword,
        used_space_only: true,
        recovery_dir: "",
        protector_id: "",
        repair_output: "X:",
    };
    let out = generate(Action::EncryptVolume, &i);
    assert_eq!(out.cmd, "manage-bde -on D: -EncryptionMethod xts_aes256 -recoverypassword -UsedSpaceOnly");
    assert_eq!(out.ps, "Enable-BitLocker -MountPoint \"D:\" -EncryptionMethod XtsAes256 -RecoveryPasswordProtector -UsedSpaceOnly");
}
```

Tests must not require admin, Windows, or a real BitLocker volume.

---

## 13. How to add a new action

1. Add a variant to `Action` in `commands.rs` (keep `Action::ALL` in sync — button ids are
   derived from its order).
2. Add a `match` arm in `generate` that builds `Output { cmd, ps }` using §4 and §6.
3. Add it to `ACTION_GROUPS` in `layout.rs` — the button and its grid slot appear
   automatically; no manual id or `MoveWindow` call.
4. Add a golden-string test in `tests/commands.rs`.
5. Add a row to the matrix in §3 of this file.

`ID_ACTION_LAST` in `controls.rs` is derived from `Action::ALL`; you only need to touch it
if the variant count changes.

If the new action needs a new input, add it to `Inputs`, to `Handles` + `create_all` +
`layout()` + `refresh()`, and to the test fixtures — in that order.

---

## 14. Do not

- Do not execute, spawn, or shell out to anything.
- Do not add elevation, admin manifests, or UAC prompts.
- Do not store, echo, or transmit user passwords or recovery keys.
- Do not rename or "correct" emitted switches except via a documented divergence in §8.
- Do not modify `2019 - BitLocker Helper/`.
- Do not format command strings inside UI code.
- Do not cache generated output — always regenerate in `refresh()`.
- Do not add dependencies beyond `windows-sys` (and `winresource` as a build-dep) without a
  reason recorded here.
- Do not reintroduce a GUI framework (eframe, iced, slint…). The UI is native on purpose.

---

## 15. Glossary

| Term | Meaning |
|---|---|
| `manage-bde` | Built-in Windows CLI for BitLocker (`%SystemRoot%\System32\manage-bde.exe`) |
| `repair-bde` | Built-in CLI that repairs a damaged BitLocker volume into a new output volume |
| `BitLocker` PS module | `Enable-BitLocker`, `Disable-BitLocker`, `Lock-BitLocker`, `Unlock-BitLocker`, `*-BitLockerKeyProtector`, `*-BitLockerAutoUnlock` |
| Protector ID | GUID identifying a key protector, from `manage-bde -protectors -get` / `Get-BitLockerVolume` |
| `.BEK` | Recovery key file written by BitLocker into the recovery-key folder |
| XTS-AES | Tweakable cipher mode used by BitLocker on modern Windows |
