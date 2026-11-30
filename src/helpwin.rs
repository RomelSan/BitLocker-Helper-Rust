//! Secondary window used for the two help topics.
//!
//! Both windows share one class, so they get the application icon and use the
//! same font size as the main window (via the `zoom` passed in by the caller).

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::controls::{self, Fonts, make_int_resource, wide};
use crate::help::HelpKind;
use crate::layout;

const HELP_CLASS: &str = "BitLockerHelp";

/// Sent to the owner when a help window is destroyed, so it can forget the handle.
pub const WM_HELP_CLOSED: u32 = WM_APP + 1;

struct HelpWin {
    kind: HelpKind,
    edit: HWND,
    fonts: Fonts,
    slot: usize,
    owner: HWND,
    zoom: f32,
}

pub fn register(instance: HINSTANCE) {
    unsafe {
        let class_name = wide(HELP_CLASS);
        let icon = LoadIconW(instance, make_int_resource(1));

        let window_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: instance,
            hIcon: icon,
            hIconSm: icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_BTNFACE as usize + 1) as HBRUSH,
            lpszClassName: class_name.as_ptr(),
            ..Default::default()
        };
        RegisterClassExW(&window_class);
    }
}

pub unsafe fn open(owner: HWND, slots: &mut [HWND; 2], kind: HelpKind, zoom: f32) {
    let slot = match kind {
        HelpKind::WithoutTpm => 0,
        HelpKind::SoftwareOnly => 1,
    };

    let existing = slots[slot];
    if !existing.is_null() && IsWindow(existing) != 0 {
        SetForegroundWindow(existing);
        return;
    }

    let state = Box::into_raw(Box::new(HelpWin {
        kind,
        edit: null_mut(),
        fonts: Fonts::default(),
        slot,
        owner,
        zoom,
    }));

    let class_name = wide(HELP_CLASS);
    let title = wide(kind.title());

    let factor = layout::layout_factor(zoom);
    let width = (760.0 * factor).round() as i32;
    let height = (580.0 * factor).round() as i32;

    let hwnd = CreateWindowExW(
        0,
        class_name.as_ptr(),
        title.as_ptr(),
        WS_OVERLAPPEDWINDOW,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        width,
        height,
        owner,
        null_mut(),
        GetModuleHandleW(null()),
        state as *const c_void,
    );

    if hwnd.is_null() {
        drop(Box::from_raw(state));
        return;
    }

    slots[slot] = hwnd;
    ShowWindow(hwnd, SW_SHOW);
    UpdateWindow(hwnd);
}

unsafe fn state(hwnd: HWND) -> *mut HelpWin {
    GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HelpWin
}

fn loword(value: isize) -> i32 {
    (value & 0xFFFF) as i32
}

fn hiword(value: isize) -> i32 {
    ((value >> 16) & 0xFFFF) as i32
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
            let pointer = state(hwnd);
            if pointer.is_null() {
                return -1;
            }
            let help = &mut *pointer;

            let class_name = wide("EDIT");

            let edit = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                class_name.as_ptr(),
                null(),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_VSCROLL
                    | ES_MULTILINE as u32
                    | ES_READONLY as u32
                    | ES_AUTOVSCROLL as u32,
                0,
                0,
                0,
                0,
                hwnd,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );

            // Same text size as the main window (9 pt * zoom).
            help.fonts = Fonts::create(controls::dpi_scale(hwnd), help.zoom);
            SendMessageW(edit, WM_SETFONT, help.fonts.ui as usize, 1);
            controls::set_multiline(edit, help.kind.text());

            help.edit = edit;
            0
        }

        WM_SIZE => {
            let pointer = state(hwnd);
            if !pointer.is_null() {
                let help = &*pointer;
                if !help.edit.is_null() {
                    MoveWindow(help.edit, 0, 0, loword(lparam), hiword(lparam), 1);
                }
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
                let help = Box::from_raw(pointer);
                help.fonts.destroy();
                SendMessageW(help.owner, WM_HELP_CLOSED, help.slot, 0);
            }
            0
        }

        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}
