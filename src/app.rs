//! Native Win32 front end.
//!
//! The UI only gathers inputs and asks [`crate::commands::generate`] for the
//! text to display. Every input change triggers [`refresh`], so the preview can
//! never go stale (divergence D4 in `project.md`).

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::commands::{Action, Inputs, generate, normalize_dir, unit_is_valid};
use crate::controls::{self, Fonts, Handles};
use crate::help::HelpKind;
use crate::helpwin;
use crate::layout;
use crate::model::{Encryption, Protector};

const MAIN_CLASS: &str = "BitLockerHelper";
const GITHUB_URL: &str = "https://github.com/RomelSan/BitLocker-Helper";

struct AppState {
    handles: Handles,
    fonts: Fonts,
    action: Action,
    scale: f32,
    zoom: f32,
    help: [HWND; 2],
}

impl AppState {
    fn new() -> Self {
        Self {
            handles: Handles::default(),
            fonts: Fonts::default(),
            action: Action::GeneralStatus,
            scale: 1.0,
            zoom: controls::DEFAULT_ZOOM,
            help: [null_mut(); 2],
        }
    }
}

/// Entry point. Returns the process exit code.
pub fn run() -> i32 {
    unsafe {
        let instance = GetModuleHandleW(null());
        if instance.is_null() {
            return 1;
        }

        let icon = LoadIconW(instance, controls::make_int_resource(1));
        let class_name = controls::wide(MAIN_CLASS);

        let window_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: instance,
            hIcon: icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_BTNFACE as usize + 1) as HBRUSH,
            lpszClassName: class_name.as_ptr(),
            hIconSm: icon,
            ..Default::default()
        };

        if RegisterClassExW(&window_class) == 0 {
            return 1;
        }

        helpwin::register(instance);

        let state = Box::into_raw(Box::new(AppState::new()));

        let mut frame = RECT {
            left: 0,
            top: 0,
            right: layout::CLIENT_W,
            bottom: layout::CLIENT_H,
        };
        AdjustWindowRectEx(&mut frame, WS_OVERLAPPEDWINDOW, 1, 0);

        let title = controls::wide(controls::APP_TITLE);
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            frame.right - frame.left,
            frame.bottom - frame.top,
            null_mut(),
            null_mut(),
            instance,
            state as *const c_void,
        );

        if hwnd.is_null() {
            drop(Box::from_raw(state));
            return 1;
        }

        // Set the caption explicitly as well as at creation, so the window
        // title is visible even if the shell misses the creation-time title.
        controls::set_text(hwnd, controls::APP_TITLE);

        ShowWindow(hwnd, SW_SHOWMAXIMIZED);
        UpdateWindow(hwnd);

        let mut message: MSG = std::mem::zeroed();
        loop {
            let result = GetMessageW(&mut message, null_mut(), 0, 0);
            if result <= 0 {
                break;
            }
            if IsDialogMessageW(hwnd, &message) == 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }

        message.wParam as i32
    }
}

unsafe fn state(hwnd: HWND) -> *mut AppState {
    GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState
}

/// `WM_GETMINMAXINFO` (and potentially other messages) arrive *before*
/// `WM_NCCREATE`, so the state pointer can legitimately be null.
unsafe fn state_ref(hwnd: HWND) -> Option<&'static mut AppState> {
    let pointer = state(hwnd);
    if pointer.is_null() {
        None
    } else {
        Some(&mut *pointer)
    }
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_NCCREATE => {
            let create = lparam as *const CREATESTRUCTW;
            if !create.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*create).lpCreateParams as isize);
            }
            1
        }

        WM_CREATE => {
            if let Some(state) = state_ref(hwnd) {
                state.scale = controls::dpi_scale(hwnd);
                state.fonts = Fonts::create(state.scale, state.zoom);
                state.handles = controls::create_all(hwnd, &state.fonts);
                build_menu(hwnd);
                layout::layout(hwnd, &state.handles, state.scale, state.zoom);
                resize_to_fit(hwnd, state.scale, state.zoom);
                refresh(hwnd, state);
            }
            0
        }

        WM_SIZE => {
            if let Some(state) = state_ref(hwnd) {
                layout::layout(hwnd, &state.handles, state.scale, state.zoom);
            }
            0
        }

        WM_GETMINMAXINFO => {
            let info = &mut *(lparam as *mut MINMAXINFO);
            let (scale, zoom) = state_ref(hwnd)
                .map(|state| (state.scale, state.zoom))
                .unwrap_or((1.0, controls::DEFAULT_ZOOM));
            let (width, height) = layout::min_outer_size(scale, zoom);
            info.ptMinTrackSize.x = width;
            info.ptMinTrackSize.y = height;
            0
        }

        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            let notification = ((wparam >> 16) & 0xFFFF) as u32;
            on_command(hwnd, id, notification);
            0
        }

        WM_CTLCOLORSTATIC => {
            let Some(state) = state_ref(hwnd) else {
                return DefWindowProcW(hwnd, message, wparam, lparam);
            };
            let hdc = wparam as HDC;
            let control = lparam as HWND;

            if control == state.handles.unit_badge {
                SetBkMode(hdc, TRANSPARENT as i32);
                let color = if unit_is_valid(&controls::get_text(state.handles.unit)) {
                    theme_color(0x2E, 0x7D, 0x32)
                } else {
                    theme_color(0xB0, 0x6A, 0x00)
                };
                SetTextColor(hdc, color);
                return controls::background_brush();
            }

            if control == state.handles.warnings {
                SetBkMode(hdc, TRANSPARENT as i32);
                SetTextColor(hdc, theme_color(0xB0, 0x6A, 0x00));
                return controls::background_brush();
            }

            DefWindowProcW(hwnd, message, wparam, lparam)
        }

        helpwin::WM_HELP_CLOSED => {
            let pointer = state(hwnd);
            if pointer.is_null() {
                return 0;
            }
            let state = &mut *pointer;
            let slot = wparam;
            if slot < state.help.len() {
                state.help[slot] = null_mut();
            }
            0
        }

        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }

        WM_DESTROY => {
            let pointer = state(hwnd);
            if !pointer.is_null() {
                let state = Box::from_raw(pointer);
                state.fonts.destroy();
                let help_windows = state.help;
                drop(state);

                // Detach the state before destroying children: their WM_DESTROY
                // sends WM_HELP_CLOSED back here.
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);

                for help in help_windows {
                    if !help.is_null() {
                        DestroyWindow(help);
                    }
                }
            }

            PostQuitMessage(0);
            0
        }

        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

unsafe fn on_command(hwnd: HWND, id: i32, notification: u32) {
    let Some(state) = state_ref(hwnd) else {
        return;
    };

    match id {
        controls::ID_UNIT
        | controls::ID_PATH
        | controls::ID_PROTECTOR_ID
        | controls::ID_REPAIR_OUTPUT
            if notification == EN_CHANGE =>
        {
            refresh(hwnd, state);
        }

        controls::ID_ENCRYPTION | controls::ID_PROTECTOR if notification == CBN_SELCHANGE => {
            refresh(hwnd, state);
        }

        controls::ID_USED_SPACE if notification == BN_CLICKED => {
            refresh(hwnd, state);
        }

        controls::ID_COPY_CMD => copy(hwnd, state, Clip::Cmd),
        controls::ID_COPY_PS => copy(hwnd, state, Clip::Ps),
        controls::ID_COPY_BOTH => copy(hwnd, state, Clip::Both),

        _ => {
            if let Some(action) = controls::action_for_id(id) {
                if notification == BN_CLICKED {
                    state.action = action;
                    refresh(hwnd, state);
                }
                return;
            }

            match id as usize {
                controls::ID_MENU_EXIT => {
                    DestroyWindow(hwnd);
                }
                controls::ID_MENU_HELP_TPM => {
                    helpwin::open(hwnd, &mut state.help, HelpKind::WithoutTpm, state.zoom);
                }
                controls::ID_MENU_HELP_SW => {
                    helpwin::open(hwnd, &mut state.help, HelpKind::SoftwareOnly, state.zoom);
                }
                controls::ID_MENU_WEBSITE => open_website(),
                controls::ID_MENU_ABOUT => show_about(hwnd),
                controls::ID_MENU_ZOOM_IN => {
                    set_zoom(hwnd, state, state.zoom + controls::ZOOM_STEP)
                }
                controls::ID_MENU_ZOOM_OUT => {
                    set_zoom(hwnd, state, state.zoom - controls::ZOOM_STEP)
                }
                controls::ID_MENU_ZOOM_RESET => {
                    set_zoom(hwnd, state, controls::DEFAULT_ZOOM);
                }
                _ => {}
            }
        }
    }
}

enum Clip {
    Cmd,
    Ps,
    Both,
}

unsafe fn copy(hwnd: HWND, state: &AppState, what: Clip) {
    let handles = &state.handles;
    let (text, label) = match what {
        Clip::Cmd => (controls::get_text(handles.cmd_out), "CMD"),
        Clip::Ps => (controls::get_text(handles.ps_out), "PowerShell"),
        Clip::Both => (
            format!(
                "{}\r\n\r\n{}",
                controls::get_text(handles.cmd_out),
                controls::get_text(handles.ps_out)
            ),
            "CMD + PowerShell",
        ),
    };

    controls::copy_to_clipboard(hwnd, &text);
    controls::set_text(handles.status, &format!("Copied {label} to the clipboard."));
}

unsafe fn refresh(hwnd: HWND, state: &mut AppState) {
    let handles = &state.handles;

    let unit = controls::get_text(handles.unit);
    let recovery_dir = controls::get_text(handles.path);
    let protector_id = controls::get_text(handles.protector_id);
    let repair_output = controls::get_text(handles.repair_output);

    let encryption =
        Encryption::ALL[controls::combo_index(handles.encryption).min(Encryption::ALL.len() - 1)];
    let protector =
        Protector::ALL[controls::combo_index(handles.protector).min(Protector::ALL.len() - 1)];
    let used_space_only = controls::is_checked(handles.used_space);

    let inputs = Inputs {
        unit: &unit,
        encryption,
        protector,
        used_space_only,
        recovery_dir: &recovery_dir,
        protector_id: &protector_id,
        repair_output: &repair_output,
    };

    let output = generate(state.action, &inputs);

    controls::set_multiline(handles.cmd_out, &output.cmd);
    controls::set_multiline(handles.ps_out, &output.ps);

    controls::set_text(
        handles.unit_badge,
        if unit_is_valid(&unit) {
            "ok"
        } else {
            "needs a drive letter"
        },
    );

    controls::enable(handles.path, protector.requires_path());

    let warnings = warnings(
        state.action,
        &unit,
        protector,
        &recovery_dir,
        &protector_id,
        &repair_output,
    );
    controls::set_multiline(handles.warnings, &warnings.join("\n"));

    controls::set_text(
        handles.status,
        &format!(
            "Showing: {} - preview updates as you type.",
            state.action.label()
        ),
    );

    InvalidateRect(handles.unit_badge, null(), 1);
    InvalidateRect(handles.warnings, null(), 1);
    let _ = hwnd;
}

fn warnings(
    action: Action,
    unit: &str,
    protector: Protector,
    recovery_dir: &str,
    protector_id: &str,
    repair_output: &str,
) -> Vec<String> {
    let mut warnings = Vec::new();

    if !unit_is_valid(unit) {
        warnings.push("Unit must be a drive letter followed by a colon, e.g. D:.".to_owned());
    }

    if protector.requires_path() && normalize_dir(recovery_dir).is_empty() {
        warnings
            .push("The Recovery Key protector needs a folder path, e.g. D:\\Recovery.".to_owned());
    }

    if action == Action::RemoveProtector && protector_id.trim().is_empty() {
        warnings.push(
            "Remove Protector needs a protector ID. Use \"List Protectors\" to find it.".to_owned(),
        );
    }

    if action == Action::ClearAutoUnlockKeys {
        warnings.push(
            "Clear Saved Keys affects the OS volume - set Unit to the OS drive (usually C:)."
                .to_owned(),
        );
    }

    if protector == Protector::TpmAndPin {
        warnings.push(
            "TPM and PIN can only protect the operating system volume (usually C:).".to_owned(),
        );
        if action == Action::UnlockVolume {
            warnings.push(
                "TPM and PIN cannot unlock a volume - choose Password, Recovery Password, or Recovery Key."
                    .to_owned(),
            );
        }
    }

    if action == Action::RepairVolume && !unit_is_valid(repair_output) {
        warnings
            .push("Repair output must be a spare drive letter, e.g. X: (a NEW disk).".to_owned());
    }

    warnings
}

unsafe fn build_menu(hwnd: HWND) {
    let bar = CreateMenu();
    let file_menu = CreatePopupMenu();
    let view_menu = CreatePopupMenu();
    let help_menu = CreatePopupMenu();

    append_menu(file_menu, MF_STRING, controls::ID_MENU_EXIT, "Exit");

    append_menu(
        view_menu,
        MF_STRING,
        controls::ID_MENU_ZOOM_IN,
        "Increase font size",
    );
    append_menu(
        view_menu,
        MF_STRING,
        controls::ID_MENU_ZOOM_OUT,
        "Decrease font size",
    );
    append_menu(view_menu, MF_SEPARATOR, 0, "");
    append_menu(
        view_menu,
        MF_STRING,
        controls::ID_MENU_ZOOM_RESET,
        "Reset font size",
    );

    append_menu(
        help_menu,
        MF_STRING,
        controls::ID_MENU_HELP_TPM,
        "BitLocker without TPM",
    );
    append_menu(
        help_menu,
        MF_STRING,
        controls::ID_MENU_HELP_SW,
        "Software encryption only",
    );
    append_menu(help_menu, MF_SEPARATOR, 0, "");
    append_menu(help_menu, MF_STRING, controls::ID_MENU_WEBSITE, "Website");
    append_menu(help_menu, MF_STRING, controls::ID_MENU_ABOUT, "About");

    let file_label = controls::wide("File");
    let view_label = controls::wide("View");
    let help_label = controls::wide("Help");
    AppendMenuW(bar, MF_POPUP, file_menu as usize, file_label.as_ptr());
    AppendMenuW(bar, MF_POPUP, view_menu as usize, view_label.as_ptr());
    AppendMenuW(bar, MF_POPUP, help_menu as usize, help_label.as_ptr());

    SetMenu(hwnd, bar);
}

unsafe fn append_menu(menu: HMENU, flags: MENU_ITEM_FLAGS, id: usize, label: &str) {
    let text = controls::wide(label);
    AppendMenuW(menu, flags, id, text.as_ptr());
}

unsafe fn open_website() {
    let operation = controls::wide("open");
    let url = controls::wide(GITHUB_URL);
    ShellExecuteW(
        null_mut(),
        operation.as_ptr(),
        url.as_ptr(),
        null(),
        null(),
        SW_SHOWNORMAL,
    );
}

unsafe fn show_about(hwnd: HWND) {
    let text = controls::wide(
        "BitLocker Helper\n\n\
         Builds manage-bde and PowerShell BitLocker commands.\n\
         Nothing is executed - copy the command and run it yourself.\n\n\
         MIT License. Original C# app by Romel Vera.",
    );
    let caption = controls::wide("About BitLocker Helper");
    MessageBoxW(
        hwnd,
        text.as_ptr(),
        caption.as_ptr(),
        MB_OK | MB_ICONINFORMATION,
    );
}

/// Change the font zoom, recreate the fonts and reflow the window.
unsafe fn set_zoom(hwnd: HWND, state: &mut AppState, zoom: f32) {
    let zoom = zoom.clamp(controls::MIN_ZOOM, controls::MAX_ZOOM);
    if (zoom - state.zoom).abs() < f32::EPSILON {
        return;
    }

    state.zoom = zoom;
    state.fonts.destroy();
    state.fonts = Fonts::create(state.scale, state.zoom);
    controls::apply_fonts(&state.handles, &state.fonts);
    layout::layout(hwnd, &state.handles, state.scale, state.zoom);
    resize_to_fit(hwnd, state.scale, state.zoom);
    refresh(hwnd, state);
    InvalidateRect(hwnd, null(), 1);
}

/// Grow the window so the bigger layout fits, but never beyond the work area.
unsafe fn resize_to_fit(hwnd: HWND, scale: f32, zoom: f32) {
    let (client_w, client_h) = layout::content_size(scale, zoom);
    let (mut width, mut height) = layout::outer_size(client_w, client_h);

    let mut work_area = RECT::default();
    if SystemParametersInfoW(
        SPI_GETWORKAREA,
        0,
        &mut work_area as *mut RECT as *mut c_void,
        0,
    ) != 0
    {
        width = width.min(work_area.right - work_area.left);
        height = height.min(work_area.bottom - work_area.top);
    }

    SetWindowPos(
        hwnd,
        null_mut(),
        0,
        0,
        width,
        height,
        SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
    );
}

/// `COLORREF` is 0x00BBGGRR.
fn theme_color(red: u32, green: u32, blue: u32) -> u32 {
    red | (green << 8) | (blue << 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_inputs_produce_no_warnings() {
        let warnings = warnings(
            Action::EncryptVolume,
            "D:",
            Protector::RecoveryKey,
            r"D:\Recovery",
            "",
            "X:",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn bad_unit_is_reported() {
        let warnings = warnings(Action::UnitStatus, "D", Protector::Password, "", "", "X:");
        assert!(warnings.iter().any(|w| w.contains("drive letter")));
    }

    #[test]
    fn recovery_key_requires_a_path() {
        let warnings = warnings(
            Action::EncryptVolume,
            "D:",
            Protector::RecoveryKey,
            "",
            "",
            "X:",
        );
        assert!(warnings.iter().any(|w| w.contains("folder path")));
    }

    #[test]
    fn remove_protector_requires_an_id() {
        let warnings = warnings(
            Action::RemoveProtector,
            "D:",
            Protector::Password,
            "",
            "  ",
            "X:",
        );
        assert!(warnings.iter().any(|w| w.contains("protector ID")));
    }

    #[test]
    fn clear_saved_keys_mentions_the_os_volume() {
        let warnings = warnings(
            Action::ClearAutoUnlockKeys,
            "C:",
            Protector::Password,
            "",
            "",
            "X:",
        );
        assert!(warnings.iter().any(|w| w.contains("OS volume")));
    }

    #[test]
    fn repair_output_must_be_a_drive_letter() {
        let warnings = warnings(Action::RepairVolume, "D:", Protector::Password, "", "", "");
        assert!(warnings.iter().any(|w| w.contains("Repair output")));
    }

    #[test]
    fn tpm_and_pin_mentions_the_os_volume() {
        let warnings = warnings(
            Action::EncryptVolume,
            "C:",
            Protector::TpmAndPin,
            "",
            "",
            "X:",
        );
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("operating system volume"))
        );
    }

    #[test]
    fn tpm_and_pin_cannot_be_used_to_unlock() {
        let warnings = warnings(
            Action::UnlockVolume,
            "D:",
            Protector::TpmAndPin,
            "",
            "",
            "X:",
        );
        assert!(warnings.iter().any(|w| w.contains("cannot unlock")));
    }
}
