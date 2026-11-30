// Hide the console window in release builds; debug builds keep it for panics.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// WinLibs 16.2 ships its own `default-manifest.o`, so linking our manifest makes
// binutils 2.47 report ".rsrc merge failure: multiple non-default manifests".
// Windows still resolves to our manifest (verified with FindResource), so this is
// link noise. Documented in project.md §11. Only linker *warnings* are muted;
// real link errors still fail the build.
#![allow(linker_messages)]
// `linker_messages` is newer than the declared MSRV; don't warn on older compilers.
#![allow(unknown_lints)]

fn main() {
    std::process::exit(bitlockerhelper::app::run());
}
