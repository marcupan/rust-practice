use minifb::{Key, KeyRepeat, Window, WindowOptions, Scale, ScaleMode};
use std::fs::File;
use std::io::Read;
use std::time::{Duration, Instant};
use std::env; // For command line arguments

// Import the Chip8 struct and constants if they were in a separate file
// mod chip8;
// use chip8::Chip8;

// --- Constants for the main loop ---
// Target FPS for timers and display updates
const TARGET_FPS: u64 = 60;
// How many CPU cycles to run per frame (adjust for desired emulation speed)
const CYCLES_PER_FRAME: u32 = 10; // ~600 Hz effective clock speed (60*10) - adjust as needed

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("CHIP-8 Emulator Starting...");

    // --- Handle Command Line Arguments ---
    let args: Vec<String> = env::args().collect();
    if args.len() != 2 {
        eprintln!("Usage: {} <path_to_rom>", args[0]);
        return Ok(()); // Exit gracefully
    }
    let rom_path = &args[1];

    // --- Initialize Emulator ---
    let mut chip8 = Chip8::new();

    // --- Load ROM ---
    println!("Loading ROM from: {}", rom_path);
    let mut rom_file = File::open(rom_path)?;
    let mut rom_data = Vec::new();
    rom_file.read_to_end(&mut rom_data)?;
    chip8.load_rom(&rom_data);

    // --- Initialize Graphics Window (minifb) ---
    let mut window = Window::new(
        "CHIP-8 Emulator - Press ESC to exit",
        SCREEN_WIDTH * 10, // Scale window for visibility
        SCREEN_HEIGHT * 10,
        WindowOptions {
            resize: false,
            scale: Scale::X1, // We handle scaling manually via buffer
            scale_mode: ScaleMode::AspectRatioStretch, // Stretch buffer to window
            ..WindowOptions::default()
        },
    )?;

    // Limit the loop speed to target FPS for timers/display
    window.limit_update_rate(Some(Duration::from_micros(1_000_000 / TARGET_FPS)));

    // Frame buffer for minifb (needs u32 format: 0xRRGGBB)
    let mut frame_buffer: Vec<u32> = vec![0; SCREEN_WIDTH * SCREEN_HEIGHT];

    // Timer for 60Hz updates
    let mut last_timer_update = Instant::now();
    let timer_interval = Duration::from_secs_f64(1.0 / TARGET_FPS as f64);

    // --- Main Emulation Loop ---
    println!("Starting emulation loop...");
    while window.is_open() && !window.is_key_down(Key::Escape) {
        // --- Handle Input ---
        // Reset keypad state every frame
        chip8.keypad = [false; NUM_KEYS];
        let keys_pressed = window.get_keys(); // Get currently pressed keys

        // Map minifb keys to CHIP-8 keys (example mapping)
        // CHIP-8:    minifb:
        // 1 2 3 C    1 2 3 4
        // 4 5 6 D    Q W E R
        // 7 8 9 E    A S D F
        // A 0 B F    Z X C V
        if let Some(keys) = keys_pressed {
            for key in keys {
                let key_index = map_key_to_chip8(key);
                if let Some(idx) = key_index {
                    chip8.keypad[idx] = true;
                    // If emulator is waiting for a key, notify it
                    if chip8.waiting_for_key {
                        chip8.key_pressed(idx as u8);
                    }
                }
            }
        }

        // --- Execute CPU Cycles ---
        // Run multiple cycles per frame for desired speed
        // Only run cycles if not waiting for a key
        if !chip8.waiting_for_key {
            for _ in 0..CYCLES_PER_FRAME {
                chip8.emulate_cycle();
                // Check if the cycle caused a wait state
                if chip8.waiting_for_key {
                    break; // Stop executing cycles this frame if waiting
                }
            }
        } else {
            // Optional: Add a small delay or yield when waiting for key
            // std::thread::sleep(Duration::from_millis(5));
        }


        // --- Update Timers at 60Hz ---
        let now = Instant::now();
        if now.duration_since(last_timer_update) >= timer_interval {
            chip8.update_timers();
            last_timer_update = now; // Reset timer
        }

        // --- Update Display ---
        if chip8.draw_flag {
            // Convert CHIP-8 display (0 or 1) to minifb buffer (u32 colors)
            for (i, pixel) in chip8.display.iter().enumerate() {
                frame_buffer[i] = if *pixel == 1 { 0x00FFFFFF } else { 0x00000000 }; // White on Black
            }
            // Update the window with the new frame buffer content
            window.update_with_buffer(&frame_buffer, SCREEN_WIDTH, SCREEN_HEIGHT)?;
            chip8.draw_flag = false; // Reset draw flag
        } else {
            // Need to call update even if buffer hasn't changed for minifb events
            window.update();
        }
    }

    println!("Emulator stopped.");
    Ok(())
}

/// Helper function to map minifb Key enum to CHIP-8 key index (0-15).
fn map_key_to_chip8(key: Key) -> Option<usize> {
    match key {
        Key::Key1 => Some(0x1), Key::Key2 => Some(0x2), Key::Key3 => Some(0x3), Key::Key4 => Some(0xC),
        Key::Q    => Some(0x4), Key::W    => Some(0x5), Key::E    => Some(0x6), Key::R    => Some(0xD),
        Key::A    => Some(0x7), Key::S    => Some(0x8), Key::D    => Some(0x9), Key::F    => Some(0xE),
        Key::Z    => Some(0xA), Key::X    => Some(0x0), Key::C    => Some(0xB), Key::V    => Some(0xF),
        _ => None, // Ignore other keys
    }
}
