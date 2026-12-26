# SharpNeTops · ESP32-C3 USB test

This Rust project targets **ESP32-C3** boards with the native USB Serial/JTAG connection. It prints uptime once a second and accepts text commands. It needs no external wiring.

From the Wirebench repository root, run `cargo run -- labs/esp32c3-test`. On a new development machine install the [ESP32-C3 Rust target](https://docs.espressif.com/projects/rust/book/getting-started/toolchain.html) with `rustup target add riscv32imc-unknown-none-elf` and install `espflash` if needed.

1. **1 · Build firmware** — Leave Target on Auto and Profile on Release. Press **Space**. Cargo selects the ELF automatically. Its name is `sharpnetops-esp32c3`, without a file extension.
2. **2 · Inspect ELF** — Press **Space**. Expect ELF32 and Riscv32.
3. **3 · Flash ESP** — Choose the port with **P**. Press **Space**, review the device and file, then **Y** only if you intend to overwrite the existing firmware.
4. **4 · Serial monitor** — Press **Space**. Look for `SharpNeTops | ESP32-C3 | uptime=1s | OK`. Press **Enter**, type `ping` and press **Enter** again for `PONG`. Try `status`, `pause`, `resume` and `help`.

To change the greeting, edit [src/main.rs](src/main.rs). The repeating message and commands are in [src/lib.rs](src/lib.rs). Rebuild and flash to see changes. To build manually, run `cargo build --release --locked` from this directory so Cargo reads [.cargo/config.toml](.cargo/config.toml).

## Blue LED on GPIO8

The demo assumes a single active-low LED on GPIO8, as on the [ESP32-C3 SuperMini](https://homeding.github.io/boards/esp32c3/super-mini-c3.htm). The [ESP32-C3-DevKitM-1](https://docs.espressif.com/projects/esp-dev-kits/en/latest/esp32c3/esp32-c3-devkitm-1/user_guide.html) has an addressable RGB LED on GPIO8 and requires a different driver.

After flashing, open **Serial monitor**, press **Enter**, type one command and press **Enter** again.

| Command | Result |
| --- | --- |
| `led on` | Drive GPIO8 low to light the LED |
| `led off` | Drive GPIO8 high to turn it off |
| `led toggle` | Reverse the current state and stop blinking |
| `led blink` | Repeat 500 ms on and 500 ms off |
| `status` | Report the LED mode and uptime |

The LED starts off. Use `pause` to silence the uptime messages while testing. Blinking and commands remain active. To change the blink timing, edit `Console::led_on` in [src/lib.rs](src/lib.rs).
