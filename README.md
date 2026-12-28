# Wirebench

A keyboard-driven Rust terminal workbench for building firmware, inspecting ELF files, flashing Espressif chips, and talking over serial.

- Works in terminals from **64 × 20** up (at **110 × 25** or larger you also get the contextual field guide and ELF section chart).
- Cross-platform desktop TUI (**Windows**, **Linux**, **macOS**) with an English interface.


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



## License

[MIT](LICENSE) © 2026 SharpNeTops. The portable Windows bundle includes third-party notices under `licenses/`.
