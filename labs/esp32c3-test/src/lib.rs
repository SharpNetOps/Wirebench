#![no_std]

//! USB console logic shared by the device and the host-side tests.

use core::fmt::{self, Write};

#[derive(Default)]
enum Led {
    #[default]
    Off,
    On,
    Blink {
        start_ms: u64,
    },
}

impl Led {
    fn name(&self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::On => "on",
            Self::Blink { .. } => "blinking",
        }
    }
}

#[derive(Default)]
pub struct Console {
    line: [u8; 32],
    len: usize,
    overflow: bool,
    paused: bool,
    last_second: u64,
    led: Led,
}

impl Console {
    pub fn led_on(&self, now_ms: u64) -> bool {
        match self.led {
            Led::Off => false,
            Led::On => true,
            Led::Blink { start_ms } => now_ms.saturating_sub(start_ms) % 1000 < 500,
        }
    }

    /// Print once per second, even if the main loop polls much faster.
    pub fn tick(&mut self, now_ms: u64, out: &mut impl Write) -> fmt::Result {
        let seconds = now_ms / 1000;
        if seconds == self.last_second {
            return Ok(());
        }
        self.last_second = seconds;
        if !self.paused {
            writeln!(out, "SharpNeTops | ESP32-C3 | uptime={seconds}s | OK")?;
        }
        Ok(())
    }

    /// Wirebench sends a trailing LF. Accept CR and CRLF from other terminals too.
    pub fn receive(&mut self, byte: u8, now_ms: u64, out: &mut impl Write) -> fmt::Result {
        if !matches!(byte, b'\r' | b'\n') {
            if self.len < self.line.len() {
                self.line[self.len] = byte.to_ascii_lowercase();
                self.len += 1;
            } else {
                self.overflow = true;
            }
            return Ok(());
        }
        let command = self.line[..self.len].trim_ascii();
        self.len = 0;
        if core::mem::take(&mut self.overflow) {
            return writeln!(out, "Command too long (32 bytes max)");
        }
        match command {
            b"" => Ok(()),
            b"ping" => writeln!(out, "PONG"),
            b"led on" | b"led off" | b"led blink" | b"led toggle" => {
                self.led = match command {
                    b"led on" => Led::On,
                    b"led off" => Led::Off,
                    b"led blink" => Led::Blink { start_ms: now_ms },
                    _ if self.led_on(now_ms) => Led::Off,
                    _ => Led::On,
                };
                writeln!(out, "GPIO8 LED: {}", self.led.name())
            }
            b"status" => {
                let mode = if self.paused { "paused" } else { "running" };
                writeln!(
                    out,
                    "ESP32-C3 | uptime={}s | heartbeat={mode} | led={}",
                    now_ms / 1000,
                    self.led.name()
                )
            }
            b"pause" => {
                self.paused = true;
                writeln!(out, "Heartbeat paused")
            }
            b"resume" => {
                self.paused = false;
                writeln!(out, "Heartbeat resumed")
            }
            b"help" => writeln!(
                out,
                "Commands: ping, status, pause, resume, help\nGPIO8: led on, led off, led toggle, led blink"
            ),
            _ => writeln!(out, "Unknown command. Type help"),
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::string::String;

    fn send(console: &mut Console, bytes: &[u8]) -> String {
        let mut output = String::new();
        for &byte in bytes {
            console.receive(byte, 7000, &mut output).unwrap();
        }
        output
    }

    #[test]
    fn replies_to_wirebench_and_other_terminals() {
        let mut console = Console::default();
        assert_eq!(send(&mut console, b"ping\nPING\r\n"), "PONG\nPONG\n");
        assert!(send(&mut console, b"status\n").contains("uptime=7s"));
        assert!(send(&mut console, b"help\n").contains("pause"));
        assert!(send(&mut console, &[b'x'; 40]).is_empty());
        assert_eq!(
            send(&mut console, b"\nping\n"),
            "Command too long (32 bytes max)\nPONG\n"
        );
    }

    #[test]
    fn heartbeat_can_be_paused_without_disabling_commands() {
        let mut console = Console::default();
        let mut output = String::new();
        for second in [0, 1, 1] {
            console.tick(second * 1000, &mut output).unwrap();
        }
        assert_eq!(output, "SharpNeTops | ESP32-C3 | uptime=1s | OK\n");
        send(&mut console, b"pause\n");
        output.clear();
        console.tick(2000, &mut output).unwrap();
        assert!(output.is_empty());
        assert_eq!(send(&mut console, b"ping\n"), "PONG\n");
        send(&mut console, b"resume\n");
        console.tick(3000, &mut output).unwrap();
        assert!(output.contains("uptime=3s"));
    }

    #[test]
    fn led_starts_off_and_only_changes_on_a_complete_command() {
        let mut console = Console::default();
        assert!(!console.led_on(0));
        assert!(send(&mut console, b"LED ON").is_empty());
        assert!(!console.led_on(7000));
        assert_eq!(send(&mut console, b"\r\n"), "GPIO8 LED: on\n");
        assert!(console.led_on(7000));
        assert!(send(&mut console, b"status\n").contains("led=on"));
        send(&mut console, b"led toggle\n");
        assert!(!console.led_on(7000));
        send(&mut console, b"led toggle\n");
        assert!(console.led_on(7000));
        send(&mut console, b"led off\n");
        assert!(!console.led_on(7000));
    }

    #[test]
    fn blink_runs_independently_of_the_heartbeat_and_can_be_stopped() {
        let mut console = Console::default();
        send(&mut console, b"pause\nled blink\n");
        assert!(console.led_on(7000));
        assert!(console.led_on(7499));
        assert!(!console.led_on(7500));
        assert!(!console.led_on(7999));
        assert!(console.led_on(8000));
        assert_eq!(send(&mut console, b"ping\n"), "PONG\n");
        assert!(send(&mut console, b"status\n").contains("led=blinking"));
        send(&mut console, b"led off\n");
        assert!(!console.led_on(9000));
    }
}
