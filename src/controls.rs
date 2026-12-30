//! Win32 control plumbing: creation, text access, fonts, clipboard.
//!
//! All `unsafe` FFI lives here (and in `app.rs` / `helpwin.rs`). The command
//! generator in `commands.rs` stays pure and testable.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_BTNFACE, CreateFontW, DEFAULT_CHARSET,
    DEFAULT_PITCH, DeleteObject, FF_DONTCARE, FF_MODERN, FIXED_PITCH, FW_BOLD, FW_NORMAL,
    GetSysColorBrush, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
use windows_sys::Win32::System::SystemServices::SS_LEFT;
use windows_sys::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_PUSHBUTTON, CB_ADDSTRING, CB_GETCURSEL,
    CB_SETCURSEL, CBS_DROPDOWNLIST, CreateWindowExW, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE,
    ES_READONLY, HMENU, SendMessageW, WM_SETFONT, WS_CHILD, WS_EX_CLIENTEDGE, WS_TABSTOP,
    WS_VISIBLE, WS_VSCROLL,
};

use crate::commands::Action;

// ---------------------------------------------------------------- control ids

pub const ID_UNIT: i32 = 100;
pub const ID_UNIT_BADGE: i32 = 101;
pub const ID_ENCRYPTION: i32 = 102;
pub const ID_PROTECTOR: i32 = 103;
pub const ID_PATH: i32 = 104;
pub const ID_USED_SPACE: i32 = 105;
pub const ID_PROTECTOR_ID: i32 = 106;
pub const ID_REPAIR_OUTPUT: i32 = 107;

pub const ID_ACTION_FIRST: i32 = 200;
pub const ID_ACTION_LAST: i32 = ID_ACTION_FIRST + 14;

pub const ID_CMD_LABEL: i32 = 300;
pub const ID_CMD_OUT: i32 = 301;
pub const ID_COPY_CMD: i32 = 302;
pub const ID_PS_LABEL: i32 = 303;
pub const ID_PS_OUT: i32 = 304;
pub const ID_COPY_PS: i32 = 305;
pub const ID_COPY_BOTH: i32 = 306;
pub const ID_WARNINGS: i32 = 307;
pub const ID_STATUS: i32 = 308;

pub const ID_MENU_EXIT: usize = 400;
pub const ID_MENU_HELP_TPM: usize = 401;
pub const ID_MENU_HELP_SW: usize = 402;
pub const ID_MENU_WEBSITE: usize = 403;
pub const ID_MENU_ABOUT: usize = 404;
pub const ID_MENU_ZOOM_IN: usize = 410;
pub const ID_MENU_ZOOM_OUT: usize = 411;
pub const ID_MENU_ZOOM_RESET: usize = 412;

/// Font size multiplier. 1.75 = 9 pt * 1.75 (one step below 2.0).
pub const DEFAULT_ZOOM: f32 = 1.75;
pub const MIN_ZOOM: f32 = 1.0;
pub const MAX_ZOOM: f32 = 4.0;
pub const ZOOM_STEP: f32 = 0.25;
pub const APP_TITLE: &str = "BitLocker Helper";

/// `Action` ↔ button id, ordered like [`Action::ALL`].
pub fn id_for_action(action: Action) -> i32 {
    let index = Action::ALL
        .iter()
        .position(|candidate| *candidate == action)
        .unwrap_or(0);
    ID_ACTION_FIRST + index as i32
}

pub fn action_for_id(id: i32) -> Option<Action> {
    let index = (id - ID_ACTION_FIRST) as usize;
    Action::ALL.get(index).copied()
}

// ------------------------------------------------------------------- handles

#[derive(Clone, Copy, Debug)]
pub struct Handles {
    pub lbl_title: HWND,
    pub lbl_volume: HWND,
    pub lbl_unit: HWND,
    pub unit: HWND,
    pub unit_badge: HWND,
    pub lbl_encryption: HWND,
    pub encryption: HWND,
    pub lbl_protector: HWND,
    pub protector: HWND,
    pub lbl_path: HWND,
    pub path: HWND,
    pub used_space: HWND,

    pub lbl_details: HWND,
    pub lbl_protector_id: HWND,
    pub protector_id: HWND,
    pub lbl_repair: HWND,
    pub repair_output: HWND,

    pub lbl_actions: HWND,
    pub group_labels: [HWND; 4],
    pub actions: [HWND; 15],

    pub cmd_label: HWND,
    pub cmd_out: HWND,
    pub copy_cmd: HWND,
    pub ps_label: HWND,
    pub ps_out: HWND,
    pub copy_ps: HWND,
    pub copy_both: HWND,

    pub warnings: HWND,
    pub status: HWND,
}

impl Default for Handles {
    fn default() -> Self {
        Self {
            lbl_title: null_mut(),
            lbl_volume: null_mut(),
            lbl_unit: null_mut(),
            unit: null_mut(),
            unit_badge: null_mut(),
            lbl_encryption: null_mut(),
            encryption: null_mut(),
            lbl_protector: null_mut(),
            protector: null_mut(),
            lbl_path: null_mut(),
            path: null_mut(),
            used_space: null_mut(),
            lbl_details: null_mut(),
            lbl_protector_id: null_mut(),
            protector_id: null_mut(),
            lbl_repair: null_mut(),
            repair_output: null_mut(),
            lbl_actions: null_mut(),
            group_labels: [null_mut(); 4],
            actions: [null_mut(); 15],
            cmd_label: null_mut(),
            cmd_out: null_mut(),
            copy_cmd: null_mut(),
            ps_label: null_mut(),
            ps_out: null_mut(),
            copy_ps: null_mut(),
            copy_both: null_mut(),
            warnings: null_mut(),
            status: null_mut(),
        }
    }
}

// --------------------------------------------------------------------- fonts

#[derive(Clone, Copy, Debug)]
pub struct Fonts {
    pub ui: HFONT,
    pub title: HFONT,
    pub mono: HFONT,
}

impl Default for Fonts {
    fn default() -> Self {
        Self {
            ui: null_mut(),
            title: null_mut(),
            mono: null_mut(),
        }
    }
}

impl Fonts {
    pub fn create(scale: f32, zoom: f32) -> Self {
        let height = -((9.0 * zoom * scale).round() as i32);
        unsafe {
            let ui_face = wide("Segoe UI");
            let mono_face = wide("Consolas");

            let ui = CreateFontW(
                height,
                0,
                0,
                0,
                FW_NORMAL as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (DEFAULT_PITCH | FF_DONTCARE) as u32,
                ui_face.as_ptr(),
            );
            let title = CreateFontW(
                height,
                0,
                0,
                0,
                FW_BOLD as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (DEFAULT_PITCH | FF_DONTCARE) as u32,
                ui_face.as_ptr(),
            );
            let mono = CreateFontW(
                height,
                0,
                0,
                0,
                FW_NORMAL as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (FIXED_PITCH | FF_MODERN) as u32,
                mono_face.as_ptr(),
            );
            Self { ui, title, mono }
        }
    }

    pub fn destroy(&self) {
        unsafe {
            if !self.ui.is_null() {
                DeleteObject(self.ui as HGDIOBJ);
            }
            if !self.title.is_null() {
                DeleteObject(self.title as HGDIOBJ);
            }
            if !self.mono.is_null() {
                DeleteObject(self.mono as HGDIOBJ);
            }
        }
    }
}

// ------------------------------------------------------------------- helpers

/// `MAKEINTRESOURCE(id)`: a small integer dressed up as a pointer, used by
/// `LoadIconW`/`LoadCursorW` to reference a resource by ordinal.
#[allow(clippy::manual_dangling_ptr)]
pub fn make_int_resource(id: usize) -> *const u16 {
    id as *const u16
}

/// NUL-terminated UTF-16, for `...W` APIs.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn dpi_scale(hwnd: HWND) -> f32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
}

pub fn background_brush() -> isize {
    unsafe { GetSysColorBrush(COLOR_BTNFACE) as isize }
}

unsafe fn make(parent: HWND, class: &str, text: &str, style: u32, ex_style: u32, id: i32) -> HWND {
    let class_w = wide(class);
    let text_w = wide(text);
    let instance = GetModuleHandleW(null());

    CreateWindowExW(
        ex_style,
        class_w.as_ptr(),
        text_w.as_ptr(),
        style,
        0,
        0,
        0,
        0,
        parent,
        id as usize as HMENU,
        instance,
        null(),
    )
}

unsafe fn set_font(hwnd: HWND, font: HFONT) {
    if !hwnd.is_null() && !font.is_null() {
        SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
    }
}

unsafe fn label(parent: HWND, text: &str, font: HFONT) -> HWND {
    let hwnd = make(
        parent,
        "STATIC",
        text,
        WS_CHILD | WS_VISIBLE | SS_LEFT,
        0,
        0,
    );
    set_font(hwnd, font);
    hwnd
}

unsafe fn edit(parent: HWND, text: &str, id: i32, font: HFONT) -> HWND {
    let hwnd = make(
        parent,
        "EDIT",
        text,
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
        WS_EX_CLIENTEDGE,
        id,
    );
    set_font(hwnd, font);
    hwnd
}

unsafe fn multiline_readonly(parent: HWND, id: i32, font: HFONT) -> HWND {
    let hwnd = make(
        parent,
        "EDIT",
        "",
        WS_CHILD
            | WS_VISIBLE
            | WS_VSCROLL
            | ES_MULTILINE as u32
            | ES_READONLY as u32
            | ES_AUTOVSCROLL as u32,
        WS_EX_CLIENTEDGE,
        id,
    );
    set_font(hwnd, font);
    hwnd
}

unsafe fn button(parent: HWND, text: &str, id: i32, font: HFONT) -> HWND {
    let hwnd = make(
        parent,
        "BUTTON",
        text,
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        id,
    );
    set_font(hwnd, font);
    hwnd
}

unsafe fn combo(parent: HWND, id: i32, font: HFONT) -> HWND {
    let hwnd = make(
        parent,
        "COMBOBOX",
        "",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
        0,
        id,
    );
    set_font(hwnd, font);
    hwnd
}

pub unsafe fn combo_add(combo: HWND, item: &str) {
    let text = wide(item);
    SendMessageW(combo, CB_ADDSTRING, 0, text.as_ptr() as LPARAM);
}

pub unsafe fn combo_select(combo: HWND, index: usize) {
    SendMessageW(combo, CB_SETCURSEL, index, 0);
}

pub unsafe fn combo_index(combo: HWND) -> usize {
    let index = SendMessageW(combo, CB_GETCURSEL, 0, 0);
    if index < 0 { 0 } else { index as usize }
}

pub unsafe fn is_checked(checkbox: HWND) -> bool {
    SendMessageW(checkbox, BM_GETCHECK, 0, 0) == BST_CHECKED as isize
}

pub unsafe fn set_checked(checkbox: HWND, checked: bool) {
    let state = if checked {
        BST_CHECKED as WPARAM
    } else {
        BST_UNCHECKED as WPARAM
    };
    SendMessageW(checkbox, BM_SETCHECK, state, 0);
}

pub unsafe fn enable(hwnd: HWND, enabled: bool) {
    EnableWindow(hwnd, enabled as i32);
}

// --------------------------------------------------------------------- texts

pub fn get_text(hwnd: HWND) -> String {
    unsafe {
        let length = windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextLengthW(hwnd);
        if length <= 0 {
            return String::new();
        }
        let mut buffer = vec![0u16; length as usize + 1];
        let written = windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextW(
            hwnd,
            buffer.as_mut_ptr(),
            buffer.len() as i32,
        );
        String::from_utf16_lossy(&buffer[..written.max(0) as usize])
    }
}

pub fn set_text(hwnd: HWND, text: &str) {
    let text_w = wide(text);
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::SetWindowTextW(hwnd, text_w.as_ptr());
    }
}

/// Multi-line edits need CRLF line breaks; the generator emits LF only.
pub fn set_multiline(hwnd: HWND, text: &str) {
    let normalized = text.replace("\r\n", "\n").replace('\n', "\r\n");
    set_text(hwnd, &normalized);
}

// ------------------------------------------------------------------ creation

pub fn create_all(parent: HWND, fonts: &Fonts) -> Handles {
    unsafe {
        let encryption = combo(parent, ID_ENCRYPTION, fonts.ui);
        for item in crate::model::Encryption::ALL {
            combo_add(encryption, item.label());
        }
        combo_select(encryption, 3); // XTS AES 256

        let protector = combo(parent, ID_PROTECTOR, fonts.ui);
        for item in crate::model::Protector::ALL {
            combo_add(protector, item.label());
        }
        combo_select(protector, 0); // Password

        let path = edit(parent, "", ID_PATH, fonts.ui);
        enable(path, false);

        let used_space = make(
            parent,
            "BUTTON",
            "Used space only",
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            0,
            ID_USED_SPACE,
        );
        set_font(used_space, fonts.ui);
        set_checked(used_space, true);

        let group_labels = std::array::from_fn(|index| {
            label(parent, crate::layout::ACTION_GROUPS[index].0, fonts.ui)
        });
        let actions = std::array::from_fn(|index| {
            let action = Action::ALL[index];
            button(parent, action.label(), id_for_action(action), fonts.ui)
        });

        Handles {
            lbl_title: label(parent, APP_TITLE, fonts.title),
            lbl_volume: label(parent, "Volume", fonts.ui),
            lbl_unit: label(parent, "Unit", fonts.ui),
            unit: edit(parent, "C:", ID_UNIT, fonts.ui),
            unit_badge: label(parent, "ok", fonts.ui),

            lbl_encryption: label(parent, "Encryption", fonts.ui),
            encryption,

            lbl_protector: label(parent, "Protector", fonts.ui),
            protector,
            lbl_path: label(parent, "Path", fonts.ui),
            path,
            used_space,

            lbl_details: label(parent, "Details", fonts.ui),
            lbl_protector_id: label(parent, "Protector ID", fonts.ui),
            protector_id: edit(parent, "", ID_PROTECTOR_ID, fonts.ui),
            lbl_repair: label(parent, "Repair output", fonts.ui),
            repair_output: edit(parent, "X:", ID_REPAIR_OUTPUT, fonts.ui),

            lbl_actions: label(parent, "Actions", fonts.ui),
            group_labels,
            actions,

            cmd_label: label(parent, "CMD", fonts.ui),
            cmd_out: multiline_readonly(parent, ID_CMD_OUT, fonts.mono),
            copy_cmd: button(parent, "Copy", ID_COPY_CMD, fonts.ui),

            ps_label: label(parent, "PowerShell", fonts.ui),
            ps_out: multiline_readonly(parent, ID_PS_OUT, fonts.mono),
            copy_ps: button(parent, "Copy", ID_COPY_PS, fonts.ui),
            copy_both: button(parent, "Copy both", ID_COPY_BOTH, fonts.ui),

            warnings: label(parent, "", fonts.ui),
            status: label(parent, "", fonts.ui),
        }
    }
}

/// Re-send `WM_SETFONT` to every control, e.g. after a zoom change.
pub fn apply_fonts(handles: &Handles, fonts: &Fonts) {
    unsafe {
        let ui_controls = [
            handles.lbl_volume,
            handles.lbl_unit,
            handles.unit,
            handles.unit_badge,
            handles.lbl_encryption,
            handles.encryption,
            handles.lbl_protector,
            handles.protector,
            handles.lbl_path,
            handles.path,
            handles.used_space,
            handles.lbl_details,
            handles.lbl_protector_id,
            handles.protector_id,
            handles.lbl_repair,
            handles.repair_output,
            handles.lbl_actions,
            handles.cmd_label,
            handles.copy_cmd,
            handles.ps_label,
            handles.copy_ps,
            handles.copy_both,
            handles.warnings,
            handles.status,
        ];

        for control in ui_controls {
            set_font(control, fonts.ui);
        }
        for control in handles.group_labels {
            set_font(control, fonts.ui);
        }
        for control in handles.actions {
            set_font(control, fonts.ui);
        }

        set_font(handles.lbl_title, fonts.title);
        set_font(handles.cmd_out, fonts.mono);
        set_font(handles.ps_out, fonts.mono);
    }
}

// ----------------------------------------------------------------- clipboard

pub fn copy_to_clipboard(owner: HWND, text: &str) {
    unsafe {
        if OpenClipboard(owner) == 0 {
            return;
        }
        EmptyClipboard();

        let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = utf16.len() * std::mem::size_of::<u16>();
        let handle: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, bytes);

        if !handle.is_null() {
            let target = GlobalLock(handle) as *mut u16;
            if !target.is_null() {
                std::ptr::copy_nonoverlapping(utf16.as_ptr(), target, utf16.len());
                GlobalUnlock(handle);
                let result = SetClipboardData(CF_UNICODETEXT as u32, handle as HANDLE);
                if result.is_null() {
                    GlobalFree(handle);
                }
            } else {
                GlobalFree(handle);
            }
        }

        CloseClipboard();
    }
}
