# BitLocker Helper

### Description

This tool constructs bitlocker command lines to use in cmd or powershell

### Usage:

Just run the app.

### Compile

The project targets Windows and pins the GNU Rust toolchain in `rust-toolchain.toml`.

Prerequisites:

- Rust 1.85 or newer (tested with 1.101.0)
- A MinGW-w64 linker with `x86_64-w64-mingw32-gcc.exe` on your `PATH`
  (for example, WinLibs POSIX/UCRT: `winget install BrechtSanders.WinLibs.POSIX.UCRT`)

From the repository root:

```powershell
# Install the pinned GNU toolchain (only needed once)
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal

# Build the release executable
cargo build --release
```

The executable is written to:

```text
target\x86_64-pc-windows-gnu\release\bitlockerhelper.exe
```

For development, run `cargo run` instead. The `.cargo/config.toml` file selects the
`x86_64-pc-windows-gnu` target automatically.

### Built on:

- Rust 1.85+ (Tested with 1.101.0)

### Requires:

- Windows 11+

### Contact

Twitter: [@RomelSan](http://www.twitter.com/RomelSan)  
Project Date: May 2, 2018  
Update Date: Dec 29, 2026

### License

MIT
