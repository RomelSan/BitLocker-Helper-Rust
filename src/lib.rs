//! Library root. The binary in `src/main.rs` is a thin wrapper around
//! [`app::run`]; the command generator is separate so it can be unit-tested
//! without creating a window.

// Every FFI function here is `unsafe fn` and is only reachable from a message
// handler that already runs inside an `unsafe` context. Writing an inner
// `unsafe {}` block around each of the ~100 calls would add noise, not safety.
// `HWND` is a raw pointer, so passing one is inherently unsafe in Win32 terms;
// clippy's pointer lints cannot add anything here.
#![allow(
    unsafe_op_in_unsafe_fn,
    clippy::missing_safety_doc,
    clippy::not_unsafe_ptr_arg_deref
)]

pub mod app;
pub mod commands;
pub mod controls;
pub mod help;
pub mod helpwin;
pub mod layout;
pub mod model;
