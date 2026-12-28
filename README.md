# Wirebench

A keyboard-driven Rust terminal workbench for building firmware, inspecting ELF files, flashing Espressif chips, and talking over serial.

- Works in terminals from **64 × 20** up (at **110 × 25** or larger you also get the contextual field guide and ELF section chart).
- Cross-platform desktop TUI (**Windows**, **Linux**, **macOS**) with an English interface.
- Opens with a 1.9-second SharpNeTops ASCII intro — press any key to skip it, or **Q** / **Ctrl+C** to quit.

![Wirebench showing an ESP32-C3 ELF and its section sizes](docs/wirebench.png)

[Features](#features) · [Quick start](#quick-start) · [Windows portable bundle](#windows-x64-portable-bundle) · [ESP32-C3 demo](#esp32-c3-demo) · [Keyboard shortcuts](#keyboard-shortcuts) · [Troubleshooting](#troubleshooting) · [Development](#development)

## Features

1. **Build firmware** — Runs `cargo build` inside your project directory using Cargo's JSON output to pick the resulting executable automatically (respecting `.cargo/config.toml`).
2. **Inspect ELF** — Reads architecture, entry point, load segments, and `.text` / `.rodata` / `.data` / `.bss` sizes offline, with a visual size chart in wide terminals.
3. **Flash ESP** — Verifies that the selected file is a little-endian 32-bit RISC-V or Xtensa ELF with a loadable segment, shows an explicit confirmation dialog, and writes via `espflash`.
4. **Serial monitor** — Built-in 8N1 serial terminal in Rust with line transmit (`LF`), idle flushing, scrollback (latest 1,000 lines), and clean port release.
5. **Board info** — Queries chip details and flash capacity via `espflash board-info`.

## Quick start

### Prerequisites

- [Stable Rust](https://rust-lang.org/tools/install/) (edition 2024). On Windows, install the **Microsoft C++ Build Tools** (Visual Studio Build Tools with the C++ workload) when prompted by `rustup`.
- For the bundled **ESP32-C3** firmware lab:
  ```sh
  rustup target add riscv32imc-unknown-none-elf
  ```
- For **Board info** and **Flash ESP**:
  ```sh
  cargo install espflash --version 4.7.0 --locked
  ```

### Run from source

Clone the repository and run from the root directory:

```sh
rustup target add riscv32imc-unknown-none-elf
cargo run --locked
```

From the repository root, `cargo run` automatically preselects [`labs/esp32c3-test`](labs/esp32c3-test/README.md). Press **Space** with **Target** on **Auto** to compile it.

You can also pass an explicit project directory or compiled ELF file:

```sh
cargo run --locked -- /path/to/your/esp-project
cargo run --locked -- /path/to/firmware.elf
```

Outside the source checkout, Wirebench defaults to the current directory.

## Windows x64 portable bundle

GitHub Actions produces `Wirebench-v0.1.0-windows-x64.zip` (plus a `.sha256` checksum) as a workflow artifact on manual runs and pushes of tags matching `v*`. Once downloaded:

1. Extract the **entire** ZIP into a writable folder. Keep `wirebench.exe`, `espflash.exe`, `firmware`, and `labs` together.
2. Open `wirebench.exe` or run `.\wirebench.exe` in Windows Terminal.
3. Press any key after the intro to inspect the bundled ESP32-C3 ELF — no board or Rust toolchain required.

> **Note:** The portable build is unsigned. The executable and offline inspection have been tested under Wine; physical Windows COM ports still need hardware verification.

See [docs/windows.txt](docs/windows.txt) for the bundled quick-start card.

## ESP32-C3 demo

The included [`labs/esp32c3-test`](labs/esp32c3-test/README.md) firmware targets **ESP32-C3** boards with native USB Serial/JTAG and an active-low LED on GPIO8 (such as the ESP32-C3 SuperMini). It prints uptime once a second and accepts interactive serial commands (`ping`, `status`, `pause`, `resume`, `help`, `led on`, `led off`, `led toggle`, `led blink`).

To build manually from the CLI, run Cargo **inside** `labs/esp32c3-test` so it reads [`.cargo/config.toml`](labs/esp32c3-test/.cargo/config.toml):

```sh
cd labs/esp32c3-test
cargo build --release --locked
```

In Wirebench:
1. **1 · Build firmware** — Leave **Target** on **Auto** and **Profile** on **Release**, then press **Space**.
2. **2 · Inspect ELF** — Press **Space**. Expect **ELF32 / Riscv32**.
3. **3 · Flash ESP** — Select your port with **P**, press **Space** to review the file and board, then **Y** to flash.
4. **4 · Serial monitor** — Press **Space** (default 115200 baud). Press **Enter**, type `ping`, and press **Enter** again.

## Learn ELF on Linux without hardware

[`labs/hello-elf`](labs/hello-elf/src/main.rs) is a small host program that averages simulated sensor readings. On Linux (where host builds produce ELF binaries), run:

```sh
cargo run --locked -- labs/hello-elf
```

1. Press **Space** to build in Release mode.
2. Press **2**, then **Space** to inspect the host ELF (Wirebench blocks `x86-64` binaries from ESP flashing).
3. Change both occurrences of `128` on `SAMPLES` in [`labs/hello-elf/src/main.rs`](labs/hello-elf/src/main.rs) to `4096`, rebuild, and inspect again to see `.rodata` grow by ~3,968 bytes.
4. Toggle **Profile** to **Debug**, rebuild, and compare file size against code size.

On Windows and macOS, `hello-elf` still compiles and passes its tests, though its host executable uses PE/Mach-O rather than ELF.

| ELF section | What it holds |
| --- | --- |
| `.text` | Machine instructions generated from Rust and its dependencies |
| `.rodata` | Read-only constants such as the sample array |
| `.data` | Writable variables with initial values |
| `.bss` | Reserved space for zero-initialized variables |

## Working with a board

1. Connect the board with a data-capable USB cable. Press **5**, then **P** to pick a port, and **Space** for chip info (this may reset the board).
2. Only build Rust projects you trust — Cargo can execute arbitrary `build.rs` scripts. Leave **Target** empty to use the project's `.cargo/config.toml`, or press **E** to set a target triple explicitly (**Ctrl+U** clears it).
3. Wirebench resolves the executable from Cargo's JSON output. If a project builds multiple binaries, a picker lets you choose one. Use **F** to open an existing ELF directly.
4. **3 · Flash ESP** checks that the binary is a little-endian 32-bit RISC-V or Xtensa ELF with a loadable segment before presenting the confirmation dialog. That check cannot identify the exact board model — verify compatibility yourself before pressing **Y**.
5. **4 · Serial monitor** uses 8N1 and appends `LF` to sent lines. Press **X** to release the port before flashing or reading board info. Monitor and flash baud rates are independent and both default to **115200**.

Settings persist for the current session. Only one background job runs at a time.

## Serial port permissions

Press **A** in **Flash ESP**, **Serial monitor**, or **Board info** to check access details for the selected port without opening or resetting the board.

- **Linux** — If a port is locked, Wirebench shows the device path and group. On supported desktops, **A** offers a temporary ACL grant via `/usr/bin/pkexec` and `/usr/bin/setfacl` for root-owned `ttyACM` / `ttyUSB` devices (no permanent rule or group change; expires on unplug). Never type a password into Wirebench.
- **Windows** — [Serial devices are opened exclusively](https://learn.microsoft.com/en-us/windows/win32/devio/communications-resource-handles). Close other serial monitors or IDEs, verify the COM number in Device Manager, and rescan with **P** then **R**.
- **macOS** — Approve USB accessories when prompted, close other monitors, and select the matching `/dev/cu.*` port.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| `1`–`5`, `Tab` / `Shift+Tab`, `←` `→` | Switch tool |
| `↑` `↓` or `K` / `J` | Move between fields or list items |
| `Enter` / `E` | Open or toggle a field / edit directly |
| `Space` | Run the selected tool or open flash review |
| `P` / `F` | Pick a serial port / pick an ELF file |
| `R` (in port picker) | Rescan serial ports |
| `A` | Show port access details (or request access on Linux) |
| `Ctrl+U` / `Esc` | Clear input / dismiss dialog |
| `PgUp` / `PgDn` / `End` | Scroll output / resume live output |
| `L` | Clear output log |
| `X` | Stop monitor or cancel running task |
| `?` / `F1` | Show guide for the active tool |
| `Q` | Quit when idle |

Path fields accept absolute paths or paths relative to the working directory where Wirebench was started (no shell expansion). In the project picker, enter a directory and choose **Select this Cargo project**.

## Troubleshooting

- **`error[E0463]: can't find crate for core` (`riscv32imc-unknown-none-elf`)** — Install the ESP32-C3 Rust target:
  ```sh
  rustup target add riscv32imc-unknown-none-elf
  ```
- **`error: linker 'link.exe' not found` (Windows)** — Install **Build Tools for Visual Studio** with the **Desktop development with C++** workload (or run from *Developer PowerShell for VS*). Even cross-compiling firmware requires MSVC to link host `build.rs` scripts and proc macros.
- **Building `labs/esp32c3-test` manually builds for the wrong target** — Run `cargo build --release --locked` from inside `labs/esp32c3-test` so Cargo reads `.cargo/config.toml`, or pass `--target riscv32imc-unknown-none-elf`.
- **Missing `espflash`** — Verify `espflash --version` in the same terminal. On Windows, Wirebench checks the folder next to `wirebench.exe` first, then `PATH`, then `$CARGO_HOME/bin` (or `~/.cargo/bin`).
- **No serial ports listed** — Check the USB cable (data, not charge-only), OS permissions, and competing serial tools. Press **R** to rescan or **E** to type a port name manually.
- **No executable / unsupported architecture** — Library-only crates produce no binary, and renaming a host executable cannot turn it into ESP firmware. Check the project's binary target and Cargo target triple.

## Repository layout

```text
src/
  main.rs       CLI entry point, terminal lifecycle, startup defaults
  app.rs        State machine, key handling, background job dispatch
  tools.rs      Tool catalogue, Cargo/espflash builders, ELF inspection
  job.rs        Background command runner and serial monitor worker
  picker.rs     Serial port, directory, ELF, and binary pickers
  access.rs     Passive port permission checks and Linux pkexec ACL flow
  ui.rs         Ratatui layout, field guides, ELF chart, modals
  ui/splash.rs  1.9s SharpNeTops ASCII intro
labs/
  esp32c3-test/ Sample ESP32-C3 firmware (native USB + GPIO8 LED)
  hello-elf/    Host-side sensor average sample for ELF inspection
scripts/
  package_windows.py  Builds the portable Windows x64 ZIP + SHA-256
docs/
  windows.txt   Quick-start text bundled inside the Windows ZIP
  wirebench.png Screenshot used in this README
```

## Development

Run the full check suite (mirrors [`.github/workflows/ci.yml`](.github/workflows/ci.yml)):

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --manifest-path labs/hello-elf/Cargo.toml
cargo test --locked --lib --manifest-path labs/esp32c3-test/Cargo.toml
cargo build --release --locked
```

And for the ESP32-C3 firmware:

```sh
cd labs/esp32c3-test
cargo fmt --check
cargo clippy --release --locked -- -D warnings
cargo build --release --locked
```

### Packaging the Windows ZIP locally

Requires **Python 3.11+** and the `riscv32imc-unknown-none-elf` Rust target:

```sh
python scripts/package_windows.py
```

The archive and its `.sha256` file are written to `dist/`.

## License

[MIT](LICENSE) © 2026 SharpNeTops. The portable Windows bundle includes third-party notices under `licenses/`.
