# Wirebench

A keyboard-driven Rust workbench for building firmware, reading ELF files and working with serial devices. The terminal interface is in English. A 110 × 25 terminal gives you a contextual guide and an ELF section chart. The compact layout works down to 64 × 20.

The SharpNeTops ASCII intro lasts 1.9 seconds. Press Space to skip it, or Q to quit.

![Wirebench showing an ESP32-C3 ELF and its section sizes](docs/wirebench.png)

## Windows x64

Extract the entire `Wirebench-v0.1.0-windows-x64.zip` into a writable folder. Open `wirebench.exe` or run `.\wirebench.exe` in Windows Terminal. Keep the included `espflash.exe`, `firmware` and `labs` folders together.

Press **Space** after the intro to inspect the bundled ESP32-C3 ELF without a board or Rust installation. Press **?** for help. The portable build is unsigned. The executable and offline inspection have been tested under Wine. Physical Windows COM ports still need verification.

[Windows quick start](docs/windows.txt) · [ESP32-C3 and GPIO8 commands](labs/esp32c3-test/README.md) · [Keyboard shortcuts](#keyboard)

## Run from source

Install [stable Rust](https://rust-lang.org/tools/install/). On Windows, follow the installer prompts for the Microsoft C++ build tools. Open a new terminal at the repository root and run

```sh
rustup target add riscv32imc-unknown-none-elf
cargo run --locked
```

For board information and flashing from a source build, install the CLI with `cargo install espflash --version 4.7.0 --locked`. The portable Windows package already includes it.

## ESP32-C3 test firmware

From the Wirebench source root, `cargo run` preselects [labs/esp32c3-test](labs/esp32c3-test/README.md). Press **Space** with Target on **Auto** to build it. Look for **ELF32 / Riscv32** in the output, then press **3** and select your port with **P**. Review the file and board before confirming. The top-level Cargo project builds the desktop TUI and cannot be flashed to the board.

An explicit directory or ELF file always overrides the default. Outside the checkout, a source build defaults to the current directory.

## Learn ELF on Linux without hardware

With a recent stable Rust toolchain on Linux, run this from the repository root.

```sh
cargo run --locked -- labs/hello-elf
```

1. Press **Space** to build the included Rust program in Release mode. The output shows the Cargo command and the executable it selected.
2. Press **2**, then **Space**. Look for the CPU architecture, entry address and section sizes. A host executable is expected here. Wirebench blocks x86-64 files from ESP flashing.
3. Open [the sample](labs/hello-elf/src/main.rs) in an editor. Change both occurrences of `128` on the **SAMPLES** declaration to `4096`. Save.
4. Press **1**, **Space**, then wait for the build to finish. Press **2**, **Space** again. Compare `.rodata` with the previous result. The larger array adds 3,968 bytes of constant data. Linker alignment may affect the exact change.
5. For a second experiment, press **1** and move down to **Profile**. Press **Enter** to toggle Debug, then rebuild and inspect. Compare the total file size with the code size.

The program averages a slice of simulated sensor readings. Run it separately with `cargo run --manifest-path labs/hello-elf/Cargo.toml`. It runs on your computer. It does not contain ESP firmware.

| ELF section | What to look for |
| --- | --- |
| `.text` | Machine instructions generated from Rust and its dependencies |
| `.rodata` | Constants such as the sample array |
| `.data` | Writable variables with initial values |
| `.bss` | Space reserved for zero-initialized variables in memory |

An executable may have other sections or use different section names. The chart scales the displayed sections to the largest one. Debug information, alignment and the flash image format all affect size. The chart does not estimate remaining flash capacity.

## Work with a board

Wirebench uses Cargo from your PATH. **Board info** and **Flash ESP** also require the external `espflash` CLI. The serial monitor runs directly in Rust.

```sh
cargo install espflash --version 4.7.0 --locked
cargo run --locked -- /path/to/your/esp-project
```

You can also open a compiled ELF directly with `cargo run --locked -- /path/to/firmware`. Rust executables often have no filename extension. Raw BIN files are unsupported.

1. Connect the board with a data cable. Press **5**, then **P**. Choose the port with the arrow keys and **Enter**. Press **Space** for chip information. This may reset the board.
2. Use a Rust project configured for that exact chip, including the toolchain, linker scripts and target it needs. Only build projects you trust, as Cargo can execute build scripts. **1** builds in the selected directory. An empty Target uses Cargo defaults, including the project's `.cargo/config.toml`. Without a configured target, Cargo typically builds for your computer. Use **E** on Target to enter a target triple. Clear it with **Ctrl+U**, then **Enter**.
3. The executable comes from Cargo's JSON output. If several binaries are produced, choose one. **2** lets you inspect the result offline. **F** also opens a file picker.
4. **3** opens the flash form. Check the ELF and port, then press **Space**. Wirebench checks for a little-endian 32-bit RISC-V or Xtensa executable with a loadable segment. This cannot identify the exact board. Check compatibility yourself. **Y** writes firmware through `espflash flash`. **Esc** cancels the review. Flashing overwrites device contents. Keep power connected until it finishes.
5. **4** opens the serial monitor form. Set the baud rate to match your firmware and press **Space**. **Enter** opens the send field. Press **Enter** again to send a line with LF. **X** releases the port. Monitor and flash baud rates are independent and default to 115200.

Settings last for the current session. One job runs at a time. The log retains the latest 1,000 entries. The serial monitor is text-oriented, uses 8N1 and flushes partial lines on an idle timeout. It is not a binary capture tool.

## Serial access on different computers

Select a port with **P**. In Flash ESP, Serial monitor or Board info, press **A** to view access details. The port list checks Unix file permissions without opening or resetting the board. A port can still be busy or blocked by the OS.

- **Linux** — If an operation encounters a locked port, Wirebench shows the device and its group. On supported desktops **A** in that dialog requests temporary read/write access for your current account. Use **Esc** to leave permissions unchanged. After the system approves the request, press **Space** to retry. Flash still requires a separate review.
- **Windows** — Close other serial tools and check the COM number in Device Manager. [Windows opens serial devices exclusively](https://learn.microsoft.com/en-us/windows/win32/devio/communications-resource-handles).
- **macOS** — Check [USB accessory approval](https://support.apple.com/en-us/102282) where applicable, close other monitors and choose the matching `/dev/cu.*` port.

The Linux request is optional. It requires a working desktop authorization agent, [pkexec](https://polkit.pages.freedesktop.org/polkit/pkexec.1.html) and [setfacl](https://man7.org/linux/man-pages/man1/setfacl.1.html) in `/usr/bin`. It applies to a root-owned USB serial device (`ttyACM` or `ttyUSB`) whose group has read/write access. Only the system ACL utility runs with elevated rights. The grant belongs to the device node and normally expires on unplug. No permanent rule or group change is made. If your system lacks these tools or uses a different policy, contact its administrator. Never type a password into Wirebench.

## Keyboard

| Keys | Action |
| --- | --- |
| 1–5, Tab / Shift+Tab, ← → | Switch tool |
| ↑ ↓ or K / J | Select a field or list item |
| Enter / E | Open or toggle a field / edit it directly |
| Space | Run the selected tool or review a flash |
| P / F | Pick a port / open an ELF |
| R in port picker | Scan again |
| A | Show port access details, or request access when offered in the dialog |
| Ctrl+U / Esc | Clear input / dismiss dialog |
| PgUp / PgDn / End | Scroll output / resume live output |
| L | Clear output |
| X | Stop monitor or request task cancellation |
| ? / F1 | Show the current tool's guide |
| Q | Quit when idle |

Path inputs accept absolute paths or paths relative to the directory where you started Wirebench. They do not expand shell expressions. In the project picker, enter a directory and choose **Select this Cargo project**.

## Troubleshooting

- **No ports** — Check the cable and OS device permissions. Close competing monitors. Press **R** to rescan or **E** to enter a port manually. espflash may require an enumerated device.
- **No executable** — A library alone produces no runnable binary. Build a project with a binary target or use **F** to select a prebuilt ELF.
- **Unsupported architecture** — Check the project's target and toolchain. Changing a filename extension cannot convert a host executable to firmware.
- **Missing espflash** — Check `espflash --version` in the same terminal. On Windows, Wirebench first checks the folder containing its executable. It then checks PATH and the bin directory in CARGO_HOME or the default user Cargo directory.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --manifest-path labs/hello-elf/Cargo.toml
cargo build --release --locked
```

The Linux tests exercise a real Cargo build, ELF inspection, flash review, terminal layouts and a pseudo-terminal serial connection. No test writes to physical hardware.

To add a tool, register it in `Tool::ALL` and define its fields, action and guide in [tools.rs](src/tools.rs). Dispatch it in [app.rs](src/app.rs). Reuse [job.rs](src/job.rs) for background commands or add a device worker there. [ui.rs](src/ui.rs) renders the catalogue and field guidance. [picker.rs](src/picker.rs) handles serial and filesystem selection.

## Packaging and CI

[GitHub Actions](.github/workflows/ci.yml) runs desktop checks on Windows, Linux and macOS and builds the ESP32-C3 example. Manual runs and pushes of tags starting with `v` also produce a Windows ZIP and SHA-256 checksum as workflow artifacts. Publishing a release is a separate step.

To build the ZIP locally on Windows x64, install Python 3.11 or newer and the Rust target above. Run `python scripts/package_windows.py` from the repository root. Find the result in `dist/`.

## License

[MIT](LICENSE) © 2026 SharpNeTops. The portable bundle includes third-party notices under `licenses/`.
