//! Deterministic layout: every control is positioned from the client rect, the
//! DPI scale and the font zoom. No control computes its own position.

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, GetClientRect, MoveWindow, WS_OVERLAPPEDWINDOW,
};

use crate::commands::Action;
use crate::controls::{Handles, id_for_action};

pub const CLIENT_W: i32 = 1000;
pub const CLIENT_H: i32 = 780;
pub const MIN_CLIENT_W: i32 = 860;
pub const MIN_CLIENT_H: i32 = 760;

/// Button groups, rendered 2 per row in this order.
pub const ACTION_GROUPS: [(&str, &[Action]); 4] = [
    (
        "Status",
        &[
            Action::GeneralStatus,
            Action::UnitStatus,
            Action::ListProtectors,
        ],
    ),
    (
        "Protectors",
        &[
            Action::EncryptVolume,
            Action::AddProtector,
            Action::RemoveProtector,
            Action::UnlockVolume,
        ],
    ),
    (
        "Auto-unlock",
        &[
            Action::EnableAutoUnlock,
            Action::DisableAutoUnlock,
            Action::ClearAutoUnlockKeys,
        ],
    ),
    (
        "Volume",
        &[
            Action::LockVolume,
            Action::SuspendBitLocker,
            Action::ResumeBitLocker,
            Action::DisableVolume,
            Action::RepairVolume,
        ],
    ),
];

/// The UI grows more slowly than the text. At zoom 2.0 the font is twice as
/// large but the boxes are ~1.4x, which keeps the window usable on 1080p.
pub fn layout_factor(zoom: f32) -> f32 {
    0.6 + 0.4 * zoom
}

#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub margin: i32,
    pub gap: i32,
    pub title_h: i32,
    pub row: i32,
    pub field_h: i32,
    pub header_h: i32,
    pub left_w: i32,
    pub label_w: i32,
    pub field_w: i32,
    pub btn_w: i32,
    pub btn_h: i32,
    pub btn_gap: i32,
    pub group_label_h: i32,
    pub status_h: i32,
}

pub fn metrics(scale: f32, zoom: f32) -> Metrics {
    let f = scale * layout_factor(zoom);
    let s = |value: i32| ((value as f32) * f).round() as i32;

    Metrics {
        margin: s(12),
        gap: s(8),
        title_h: s(26),
        row: s(32),
        field_h: s(24),
        header_h: s(20),
        left_w: s(380),
        label_w: s(96),
        field_w: s(200),
        btn_w: s(176),
        btn_h: s(26),
        btn_gap: s(8),
        group_label_h: s(16),
        status_h: s(24),
    }
}

pub fn content_size(scale: f32, zoom: f32) -> (i32, i32) {
    let f = scale * layout_factor(zoom);
    (
        (CLIENT_W as f32 * f).round() as i32,
        (CLIENT_H as f32 * f).round() as i32,
    )
}

pub fn min_outer_size(scale: f32, zoom: f32) -> (i32, i32) {
    let f = scale * layout_factor(zoom);
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: (MIN_CLIENT_W as f32 * f).round() as i32,
        bottom: (MIN_CLIENT_H as f32 * f).round() as i32,
    };
    unsafe {
        AdjustWindowRectEx(&mut rect, WS_OVERLAPPEDWINDOW, 1, 0);
    }
    (rect.right - rect.left, rect.bottom - rect.top)
}

pub fn outer_size(client_w: i32, client_h: i32) -> (i32, i32) {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: client_w,
        bottom: client_h,
    };
    unsafe {
        AdjustWindowRectEx(&mut rect, WS_OVERLAPPEDWINDOW, 1, 0);
    }
    (rect.right - rect.left, rect.bottom - rect.top)
}

pub unsafe fn layout(hwnd: HWND, handles: &Handles, scale: f32, zoom: f32) {
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    let client_w = client.right - client.left;
    let client_h = client.bottom - client.top;
    if client_w <= 0 || client_h <= 0 {
        return;
    }

    let m = metrics(scale, zoom);
    let place = |control: HWND, x: i32, y: i32, w: i32, h: i32| {
        if !control.is_null() {
            MoveWindow(control, x, y, w.max(1), h.max(1), 1);
        }
    };

    // ------------------------------------------------------------ left column
    let x = m.margin;
    let content_y = m.margin + m.title_h + m.gap / 2;
    place(
        handles.lbl_title,
        m.margin,
        m.margin,
        client_w - 2 * m.margin,
        m.title_h,
    );

    let mut y = content_y;

    place(handles.lbl_volume, x, y, m.left_w, m.header_h);
    y += m.header_h;

    place(
        handles.lbl_unit,
        x,
        y + (m.field_h - m.header_h) / 2,
        m.label_w,
        m.header_h,
    );
    place(handles.unit, x + m.label_w, y, m.field_h * 4, m.field_h);
    place(
        handles.unit_badge,
        x + m.label_w + m.field_h * 4 + m.gap,
        y + (m.field_h - m.header_h) / 2,
        m.field_h * 6,
        m.header_h,
    );
    y += m.row;

    place(
        handles.lbl_encryption,
        x,
        y + (m.field_h - m.header_h) / 2,
        m.label_w,
        m.header_h,
    );
    place(
        handles.encryption,
        x + m.label_w,
        y,
        m.field_w,
        m.field_h * 8,
    );
    y += m.row;

    place(
        handles.lbl_protector,
        x,
        y + (m.field_h - m.header_h) / 2,
        m.label_w,
        m.header_h,
    );
    place(
        handles.protector,
        x + m.label_w,
        y,
        m.field_w,
        m.field_h * 6,
    );
    y += m.row;

    place(
        handles.lbl_path,
        x,
        y + (m.field_h - m.header_h) / 2,
        m.label_w,
        m.header_h,
    );
    place(handles.path, x + m.label_w, y, m.field_w, m.field_h);
    y += m.row;

    place(handles.used_space, x + m.label_w, y, m.field_w, m.field_h);
    y += m.row;

    // details
    y += m.gap;
    place(handles.lbl_details, x, y, m.left_w, m.header_h);
    y += m.header_h;

    place(
        handles.lbl_protector_id,
        x,
        y + (m.field_h - m.header_h) / 2,
        m.label_w,
        m.header_h,
    );
    place(
        handles.protector_id,
        x + m.label_w,
        y,
        m.field_w + m.field_h,
        m.field_h,
    );
    y += m.row;

    place(
        handles.lbl_repair,
        x,
        y + (m.field_h - m.header_h) / 2,
        m.label_w,
        m.header_h,
    );
    place(
        handles.repair_output,
        x + m.label_w,
        y,
        m.field_h * 3,
        m.field_h,
    );
    y += m.row;

    // actions
    y += m.gap;
    place(handles.lbl_actions, x, y, m.left_w, m.header_h);
    y += m.header_h;

    for (group_index, (_, actions)) in ACTION_GROUPS.iter().enumerate() {
        place(
            handles.group_labels[group_index],
            x,
            y,
            m.left_w,
            m.group_label_h,
        );
        y += m.group_label_h + m.btn_gap / 2;

        for (index, action) in actions.iter().enumerate() {
            let column = index % 2;
            if column == 0 && index > 0 {
                y += m.btn_h + m.btn_gap;
            }
            let bx = x + column as i32 * (m.btn_w + m.btn_gap);
            place(
                handles.actions
                    [(id_for_action(*action) - crate::controls::ID_ACTION_FIRST) as usize],
                bx,
                y,
                m.btn_w,
                m.btn_h,
            );
        }
        y += m.btn_h + m.btn_gap;
    }

    // ----------------------------------------------------------- right column
    let rx = m.margin + m.left_w + m.gap;
    let rw = (client_w - rx - m.margin).max(m.field_w);
    let mut ry = content_y;

    place(handles.cmd_label, rx, ry, rw - m.btn_w, m.header_h);
    place(
        handles.copy_cmd,
        rx + rw - m.field_h * 3,
        ry - m.field_h / 8,
        m.field_h * 3,
        m.field_h,
    );
    ry += m.field_h + m.gap / 2;

    let cmd_h = m.field_h * 3;
    place(handles.cmd_out, rx, ry, rw, cmd_h);
    ry += cmd_h + m.gap;

    place(handles.ps_label, rx, ry, rw - m.field_h * 7, m.header_h);
    place(
        handles.copy_both,
        rx + rw - m.field_h * 3 - m.field_h * 4,
        ry - m.field_h / 8,
        m.field_h * 3 + m.field_h / 2,
        m.field_h,
    );
    place(
        handles.copy_ps,
        rx + rw - m.field_h * 3,
        ry - m.field_h / 8,
        m.field_h * 3,
        m.field_h,
    );
    ry += m.field_h + m.gap / 2;

    let bottom = client_h - m.status_h - m.margin;
    let warnings_h = m.field_h * 2 + m.gap / 2;
    let ps_h = (bottom - warnings_h - m.gap - ry).max(m.field_h * 2);
    place(handles.ps_out, rx, ry, rw, ps_h);
    ry += ps_h + m.gap;

    place(handles.warnings, rx, ry, rw, warnings_h);

    // --------------------------------------------------------- status strip
    place(
        handles.status,
        m.margin,
        client_h - m.status_h,
        client_w - 2 * m.margin,
        m.status_h - m.gap / 4,
    );
}
