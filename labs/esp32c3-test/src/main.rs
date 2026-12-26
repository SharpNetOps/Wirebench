#![no_std]
#![no_main]

//! ESP32-C3 with native USB and an active-low blue LED on GPIO8.

use core::fmt::Write;
use esp_hal::{
    delay::Delay,
    gpio::{Level, Output, OutputConfig},
    time::Instant,
    usb::usb_serial_jtag::UsbSerialJtag,
};
use sharpnetops_esp32c3::Console;

// espflash uses this descriptor when it prepares the application image.
esp_bootloader_esp_idf::esp_app_desc!();

#[esp_hal::main]
fn main() -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default());
    // On the SuperMini, HIGH keeps the blue LED off at startup.
    let mut led = Output::new(peripherals.GPIO8, Level::High, OutputConfig::default());
    let mut usb = UsbSerialJtag::new(peripherals.USB_DEVICE);
    let mut console = Console::default();
    let start = Instant::now();
    let delay = Delay::new();

    let _ = writeln!(usb, "SharpNeTops | ESP32-C3 ready | type help");
    loop {
        let now_ms = start.elapsed().as_millis();
        // Limit each read burst so the clock still updates under heavy input.
        for _ in 0..64 {
            let Ok(byte) = usb.read_byte() else { break };
            let _ = console.receive(byte, now_ms, &mut usb);
        }
        // Compute the blink phase without delaying incoming USB commands.
        let on = console.led_on(now_ms);
        if on != led.is_set_low() {
            if on {
                led.set_low(); // LED on
            } else {
                led.set_high(); // LED off
            }
        }
        let _ = console.tick(now_ms, &mut usb);
        delay.delay_millis(5);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
