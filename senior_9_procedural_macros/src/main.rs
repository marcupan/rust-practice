// --- Constants ---
const SCREEN_WIDTH: usize = 64;
const SCREEN_HEIGHT: usize = 32;
const RAM_SIZE: usize = 4096;
const NUM_REGS: usize = 16;
const STACK_SIZE: usize = 16;
const NUM_KEYS: usize = 16;
const FONT_SET_SIZE: usize = 80; // 16 chars * 5 bytes
const FONT_SET_START_ADDRESS: usize = 0x050; // Common start address for font
const PROGRAM_START_ADDRESS: usize = 0x200; // ROMs loaded starting here

// Standard CHIP-8 font set (0-F)
const FONT_SET: [u8; FONT_SET_SIZE] = [
    0xF0, 0x90, 0x90, 0x90, 0xF0, // 0
    0x20, 0x60, 0x20, 0x20, 0x70, // 1
    0xF0, 0x10, 0xF0, 0x80, 0xF0, // 2
    0xF0, 0x10, 0xF0, 0x10, 0xF0, // 3
    0x90, 0x90, 0xF0, 0x10, 0x10, // 4
    0xF0, 0x80, 0xF0, 0x10, 0xF0, // 5
    0xF0, 0x80, 0xF0, 0x90, 0xF0, // 6
    0xF0, 0x10, 0x20, 0x40, 0x40, // 7
    0xF0, 0x90, 0xF0, 0x90, 0xF0, // 8
    0xF0, 0x90, 0xF0, 0x10, 0xF0, // 9
    0xF0, 0x90, 0xF0, 0x90, 0x90, // A
    0xE0, 0x90, 0xE0, 0x90, 0xE0, // B
    0xF0, 0x80, 0x80, 0x80, 0xF0, // C
    0xE0, 0x90, 0x90, 0x90, 0xE0, // D
    0xF0, 0x80, 0xF0, 0x80, 0xF0, // E
    0xF0, 0x80, 0xF0, 0x80, 0x80, // F
];

/// Represents the state of the CHIP-8 virtual machine.
struct Chip8 {
    // Memory (4K)
    memory: [u8; RAM_SIZE],
    // General purpose registers (V0-VF)
    v_reg: [u8; NUM_REGS],
    // Index register
    i_reg: u16,
    // Program Counter
    pc: u16,
    // Stack for subroutine calls
    stack: [u16; STACK_SIZE],
    // Stack Pointer
    sp: u8,
    // Delay Timer
    delay_timer: u8,
    // Sound Timer (we won't implement sound output, just the timer)
    sound_timer: u8,
    // State of the 16 keys (true = pressed)
    keypad: [bool; NUM_KEYS],
    // Display buffer (64x32 pixels) - u8 for simplicity (0 or 1)
    display: [u8; SCREEN_WIDTH * SCREEN_HEIGHT],
    // Flag to indicate the display needs to be redrawn
    draw_flag: bool,
    // Flag to indicate the emulator is waiting for a key press (for FX0A)
    waiting_for_key: bool,
    // Register index where the waited key should be stored
    key_wait_reg: usize,
}

impl Chip8 {
    /// Creates a new, initialized Chip8 instance.
    fn new() -> Self {
        let mut chip8 = Self {
            memory: [0; RAM_SIZE],
            v_reg: [0; NUM_REGS],
            i_reg: 0,
            pc: PROGRAM_START_ADDRESS as u16, // Programs start at 0x200
            stack: [0; STACK_SIZE],
            sp: 0,
            delay_timer: 0,
            sound_timer: 0,
            keypad: [false; NUM_KEYS],
            display: [0; SCREEN_WIDTH * SCREEN_HEIGHT],
            draw_flag: false,
            waiting_for_key: false,
            key_wait_reg: 0,
        };

        // Load font set into memory
        let start = FONT_SET_START_ADDRESS;
        let end = start + FONT_SET_SIZE;
        chip8.memory[start..end].copy_from_slice(&FONT_SET);

        chip8
    }

    /// Loads a CHIP-8 ROM into memory.
    fn load_rom(&mut self, rom_data: &[u8]) {
        let start = PROGRAM_START_ADDRESS;
        let end = start + rom_data.len();
        if end > RAM_SIZE {
            panic!("ROM too large for memory!");
        }
        // Copy ROM data into memory starting at 0x200
        self.memory[start..end].copy_from_slice(rom_data);
        println!("Loaded ROM: {} bytes, starting at 0x{:X}", rom_data.len(), start);
        // Reset PC just in case load_rom is called after some execution
        self.pc = PROGRAM_START_ADDRESS as u16;
    }

    /// Handles the key press event needed by the FX0A instruction.
    /// If the emulator is waiting for a key, stores the key code and resumes execution.
    fn key_pressed(&mut self, key_code: u8) {
        if self.waiting_for_key {
            if key_code < NUM_KEYS as u8 { // Ensure valid key code
                println!("Key pressed ({}), resuming execution.", key_code);
                self.v_reg[self.key_wait_reg] = key_code;
                self.waiting_for_key = false; // Stop waiting
            } else {
                eprintln!("Warning: Invalid key code {} received while waiting.", key_code);
            }
        }
    }

    /// Executes a single fetch-decode-execute cycle.
    fn emulate_cycle(&mut self) {
        // If waiting for key press (FX0A), do nothing until key is received
        if self.waiting_for_key {
            // println!("Waiting for key press..."); // Can be noisy
            return;
        }

        // --- Fetch Opcode ---
        // Opcodes are 2 bytes long, stored big-endian
        let pc = self.pc as usize;
        if pc + 1 >= RAM_SIZE {
            eprintln!("Error: Program Counter out of bounds (0x{:X})!", self.pc);
            // Consider halting or handling this error more gracefully
            self.pc = PROGRAM_START_ADDRESS as u16; // Reset PC perhaps?
            return;
        }
        let opcode: u16 = (self.memory[pc] as u16) << 8 | (self.memory[pc + 1] as u16);

        // Increment PC before execution (most instructions advance by 2)
        // Jumps/Calls will overwrite this in execute phase
        self.pc += 2;

        // --- Decode and Execute Opcode ---
        // Extract nibbles and other parts from the opcode
        let nnn = opcode & 0x0FFF;          // Lowest 12 bits (address)
        let n = (opcode & 0x000F) as usize; // Lowest 4 bits (height/nibble)
        let x = ((opcode & 0x0F00) >> 8) as usize; // Lower nibble of high byte (reg index)
        let y = ((opcode & 0x00F0) >> 4) as usize; // Upper nibble of low byte (reg index)
        let kk = (opcode & 0x00FF) as u8;   // Lowest 8 bits (byte value)

        // Use match to decode based on the first nibble
        match opcode & 0xF000 {
            0x0000 => match opcode & 0x00FF {
                // 00E0: Clear the display
                0xE0 => {
                    //println!("EXEC: 00E0 - CLS");
                    self.display = [0; SCREEN_WIDTH * SCREEN_HEIGHT];
                    self.draw_flag = true;
                }
                // 00EE: Return from subroutine
                0xEE => {
                    //println!("EXEC: 00EE - RET");
                    if self.sp == 0 {
                        panic!("Stack underflow!");
                    }
                    self.sp -= 1; // Point to the last return address
                    self.pc = self.stack[self.sp as usize]; // Set PC to return address
                }
                // 0nnn: SYS addr (ignored by modern interpreters)
                _ => { /*println!("EXEC: 0nnn - SYS (ignored)");*/ }
            },
            // 1nnn: Jump to location nnn
            0x1000 => {
                //println!("EXEC: 1nnn - JP 0x{:X}", nnn);
                self.pc = nnn;
            }
            // 2nnn: Call subroutine at nnn
            0x2000 => {
                //println!("EXEC: 2nnn - CALL 0x{:X}", nnn);
                if self.sp >= STACK_SIZE as u8 {
                    panic!("Stack overflow!");
                }
                self.stack[self.sp as usize] = self.pc; // Store current PC (already incremented)
                self.sp += 1; // Increment stack pointer
                self.pc = nnn; // Jump to subroutine
            }
            // 3xkk: Skip next instruction if Vx == kk
            0x3000 => {
                //println!("EXEC: 3xkk - SE V{:X}, 0x{:X}", x, kk);
                if self.v_reg[x] == kk {
                    self.pc += 2; // Skip next 2-byte instruction
                }
            }
            // 4xkk: Skip next instruction if Vx != kk
            0x4000 => {
                //println!("EXEC: 4xkk - SNE V{:X}, 0x{:X}", x, kk);
                if self.v_reg[x] != kk {
                    self.pc += 2;
                }
            }
            // 5xy0: Skip next instruction if Vx == Vy
            0x5000 => {
                if opcode & 0x000F != 0 { /* Invalid opcode format for 5xy0 */ return; }
                //println!("EXEC: 5xy0 - SE V{:X}, V{:X}", x, y);
                if self.v_reg[x] == self.v_reg[y] {
                    self.pc += 2;
                }
            }
            // 6xkk: Set Vx = kk
            0x6000 => {
                //println!("EXEC: 6xkk - LD V{:X}, 0x{:X}", x, kk);
                self.v_reg[x] = kk;
            }
            // 7xkk: Set Vx = Vx + kk (Addition without carry flag set)
            0x7000 => {
                //println!("EXEC: 7xkk - ADD V{:X}, 0x{:X}", x, kk);
                self.v_reg[x] = self.v_reg[x].wrapping_add(kk);
            }
            // 8xyN: Various arithmetic/bitwise operations
            0x8000 => {
                match opcode & 0x000F {
                    // 8xy0: Set Vx = Vy
                    0x0 => {
                        //println!("EXEC: 8xy0 - LD V{:X}, V{:X}", x, y);
                        self.v_reg[x] = self.v_reg[y];
                    }
                    // 8xy1: Set Vx = Vx OR Vy
                    0x1 => {
                        // println!("EXEC: 8xy1 - OR V{:X}, V{:X}", x, y);
                        self.v_reg[x] |= self.v_reg[y];
                        // Original interpreter quirks: VF reset to 0
                        // self.v_reg[0xF] = 0;
                    }
                    // 8xy2: Set Vx = Vx AND Vy
                    0x2 => {
                        // println!("EXEC: 8xy2 - AND V{:X}, V{:X}", x, y);
                        self.v_reg[x] &= self.v_reg[y];
                        // self.v_reg[0xF] = 0;
                    }
                    // 8xy3: Set Vx = Vx XOR Vy
                    0x3 => {
                        // println!("EXEC: 8xy3 - XOR V{:X}, V{:X}", x, y);
                        self.v_reg[x] ^= self.v_reg[y];
                        // self.v_reg[0xF] = 0;
                    }
                    // 8xy4: Set Vx = Vx + Vy, set VF = carry
                    0x4 => {
                        // println!("EXEC: 8xy4 - ADD V{:X}, V{:X}", x, y);
                        let vx = self.v_reg[x] as u16;
                        let vy = self.v_reg[y] as u16;
                        let sum = vx + vy;
                        self.v_reg[x] = sum as u8; // Lower 8 bits stored in Vx
                        self.v_reg[0xF] = if sum > 0xFF { 1 } else { 0 }; // Set carry flag
                    }
                    // 8xy5: Set Vx = Vx - Vy, set VF = NOT borrow
                    0x5 => {
                        // println!("EXEC: 8xy5 - SUB V{:X}, V{:X}", x, y);
                        let vx = self.v_reg[x];
                        let vy = self.v_reg[y];
                        // VF is 1 if Vx > Vy (no borrow), 0 otherwise
                        self.v_reg[0xF] = if vx >= vy { 1 } else { 0 };
                        self.v_reg[x] = vx.wrapping_sub(vy);
                    }
                    // 8xy6: Set Vx = Vx SHR 1 (Shift Vx right by 1)
                    // VF is set to the least significant bit of Vx before the shift.
                    // Ambiguity: Some sources say Vx=Vy>>1. We use Vx=Vx>>1 (common).
                    0x6 => {
                        //println!("EXEC: 8xy6 - SHR V{:X}", x);
                        let lsb = self.v_reg[x] & 1; // Store least significant bit
                        self.v_reg[x] >>= 1;          // Shift right
                        self.v_reg[0xF] = lsb;         // Set VF to LSB
                    }
                    // 8xy7: Set Vx = Vy - Vx, set VF = NOT borrow
                    0x7 => {
                        // println!("EXEC: 8xy7 - SUBN V{:X}, V{:X}", x, y);
                        let vx = self.v_reg[x];
                        let vy = self.v_reg[y];
                        // VF is 1 if Vy > Vx (no borrow), 0 otherwise
                        self.v_reg[0xF] = if vy >= vx { 1 } else { 0 };
                        self.v_reg[x] = vy.wrapping_sub(vx);
                    }
                    // 8xyE: Set Vx = Vx SHL 1 (Shift Vx left by 1)
                    // VF is set to the most significant bit of Vx before the shift.
                    // Ambiguity: Some sources say Vx=Vy<<1. We use Vx=Vx<<1 (common).
                    0xE => {
                        // println!("EXEC: 8xyE - SHL V{:X}", x);
                        let msb = (self.v_reg[x] >> 7) & 1; // Store most significant bit
                        self.v_reg[x] <<= 1;           // Shift left
                        self.v_reg[0xF] = msb;          // Set VF to MSB
                    }
                    _ => eprintln!("Warning: Unknown 8xyN opcode: 0x{:X}", opcode),
                }
            }
            // 9xy0: Skip next instruction if Vx != Vy
            0x9000 => {
                if opcode & 0x000F != 0 { /* Invalid opcode format for 9xy0 */ return; }
                //println!("EXEC: 9xy0 - SNE V{:X}, V{:X}", x, y);
                if self.v_reg[x] != self.v_reg[y] {
                    self.pc += 2;
                }
            }
            // Annn: Set I = nnn
            0xA000 => {
                //println!("EXEC: Annn - LD I, 0x{:X}", nnn);
                self.i_reg = nnn;
            }
            // Bnnn: Jump to location nnn + V0
            0xB000 => {
                // println!("EXEC: Bnnn - JP V0, 0x{:X}", nnn);
                self.pc = nnn + (self.v_reg[0] as u16);
            }
            // Cxkk: Set Vx = random byte AND kk
            0xC000 => {
                //println!("EXEC: Cxkk - RND V{:X}, 0x{:X}", x, kk);
                let random_byte: u8 = rand::random();
                self.v_reg[x] = random_byte & kk;
            }
            // Dxyn: Display n-byte sprite starting at memory I at (Vx, Vy), set VF = collision.
            0xD000 => {
                // println!("EXEC: Dxyn - DRW V{:X}, V{:X}, {}", x, y, n);
                // Get coordinates, wrap around screen edges
                let start_x = (self.v_reg[x] % SCREEN_WIDTH as u8) as usize;
                let start_y = (self.v_reg[y] % SCREEN_HEIGHT as u8) as usize;

                // Assume no collision initially
                self.v_reg[0xF] = 0;

                // Iterate through each row of the sprite (n rows)
                for row_idx in 0..n {
                    let y = start_y + row_idx;
                    // Stop if we go past the bottom edge
                    if y >= SCREEN_HEIGHT {
                        break;
                    }

                    // Get the sprite byte for the current row from memory[I + row_idx]
                    let sprite_byte = self.memory[(self.i_reg as usize) + row_idx];

                    // Iterate through each bit of the sprite byte (8 pixels wide)
                    for bit_idx in 0..8 {
                        let x = start_x + bit_idx;
                        // Stop if we go past the right edge
                        if x >= SCREEN_WIDTH {
                            break;
                        }

                        // Get the pixel value (1 if the sprite bit is set)
                        let sprite_pixel = (sprite_byte >> (7 - bit_idx)) & 1;

                        // If the sprite pixel is set (1), then we might draw/erase
                        if sprite_pixel == 1 {
                            // Calculate the index in the 1D display buffer
                            let display_idx = y * SCREEN_WIDTH + x;
                            // Get the current pixel value on the screen
                            let screen_pixel = self.display[display_idx];
                            // Check for collision: if both screen and sprite pixel are 1
                            if screen_pixel == 1 {
                                self.v_reg[0xF] = 1; // Collision detected!
                            }
                            // XOR the sprite pixel onto the screen pixel
                            self.display[display_idx] ^= 1;
                        }
                    }
                }
                // Set the draw flag so the main loop knows to update the window
                self.draw_flag = true;
            }
            // ExNN: Keypad operations
            0xE000 => {
                match opcode & 0x00FF {
                    // Ex9E: Skip next instruction if key with the value of Vx is pressed.
                    0x9E => {
                        //println!("EXEC: Ex9E - SKP V{:X}", x);
                        let key_code = self.v_reg[x] as usize;
                        if key_code < NUM_KEYS && self.keypad[key_code] {
                            self.pc += 2;
                        }
                    }
                    // ExA1: Skip next instruction if key with the value of Vx is NOT pressed.
                    0xA1 => {
                        //println!("EXEC: ExA1 - SKNP V{:X}", x);
                        let key_code = self.v_reg[x] as usize;
                        if key_code >= NUM_KEYS || !self.keypad[key_code] {
                            self.pc += 2;
                        }
                    }
                    _ => eprintln!("Warning: Unknown ExNN opcode: 0x{:X}", opcode),
                }
            }
            // FxNN: Various operations
            0xF000 => {
                match opcode & 0x00FF {
                    // Fx07: Set Vx = delay timer value.
                    0x07 => {
                        // println!("EXEC: Fx07 - LD V{:X}, DT", x);
                        self.v_reg[x] = self.delay_timer;
                    }
                    // Fx0A: Wait for a key press, store the value of the key in Vx.
                    // Halts execution until a key is pressed.
                    0x0A => {
                        // println!("EXEC: Fx0A - LD V{:X}, K", x);
                        self.waiting_for_key = true;
                        self.key_wait_reg = x;
                        // Don't increment PC here, effectively halting until key press handler resumes
                        // We already incremented PC by 2 at the start, so decrement it back.
                        // self.pc -= 2; // NO! We should just not proceed until key is pressed.
                        // The emulate_cycle will just return early while waiting_for_key is true.
                    }
                    // Fx15: Set delay timer = Vx.
                    0x15 => {
                        // println!("EXEC: Fx15 - LD DT, V{:X}", x);
                        self.delay_timer = self.v_reg[x];
                    }
                    // Fx18: Set sound timer = Vx.
                    0x18 => {
                        // println!("EXEC: Fx18 - LD ST, V{:X}", x);
                        self.sound_timer = self.v_reg[x];
                    }
                    // Fx1E: Set I = I + Vx. VF is not affected by spec, but some old impls set carry. We ignore VF.
                    0x1E => {
                        //println!("EXEC: Fx1E - ADD I, V{:X}", x);
                        // Add Vx to I, handle potential overflow if needed (though I is u16)
                        // Using wrapping_add might be safer if overflow matters, but standard behavior usually ignores it.
                        self.i_reg = self.i_reg.wrapping_add(self.v_reg[x] as u16);
                        // Optional: Set VF on overflow? Cowgod's ref says no.
                        // let sum = self.i_reg as u32 + self.v_reg[x] as u32;
                        // self.v_reg[0xF] = if sum > 0xFFFF { 1 } else { 0 };
                        // self.i_reg = sum as u16;
                    }
                    // Fx29: Set I = location of sprite for digit Vx.
                    // Fontset loaded at FONT_SET_START_ADDRESS, each char is 5 bytes high.
                    0x29 => {
                        // println!("EXEC: Fx29 - LD F, V{:X}", x);
                        let digit = self.v_reg[x] & 0x0F; // Get the digit (0-15)
                        // Calculate address: start + digit * 5 bytes per char
                        self.i_reg = (FONT_SET_START_ADDRESS as u16) + (digit as u16 * 5);
                    }
                    // Fx33: Store BCD representation of Vx in memory locations I, I+1, and I+2.
                    // Takes the decimal value of Vx, places hundreds digit at M[I], tens at M[I+1], ones at M[I+2].
                    0x33 => {
                        //println!("EXEC: Fx33 - LD B, V{:X}", x);
                        let vx_val = self.v_reg[x];
                        let i = self.i_reg as usize;
                        if i + 2 >= RAM_SIZE {
                            eprintln!("Error: BCD write out of bounds (I=0x{:X})!", self.i_reg);
                            return;
                        }
                        // Extract digits
                        self.memory[i] = vx_val / 100;        // Hundreds digit
                        self.memory[i + 1] = (vx_val / 10) % 10; // Tens digit
                        self.memory[i + 2] = vx_val % 10;         // Ones digit
                    }
                    // Fx55: Store registers V0 through Vx in memory starting at location I.
                    // I is modified afterwards in most modern interpreters (I = I + x + 1).
                    0x55 => {
                        //println!("EXEC: Fx55 - LD [I], V{:X}", x);
                        let i = self.i_reg as usize;
                        if i + x >= RAM_SIZE {
                            eprintln!("Error: Register dump (Fx55) out of bounds (I=0x{:X}, x={})!", self.i_reg, x);
                            return;
                        }
                        for idx in 0..=x {
                            self.memory[i + idx] = self.v_reg[idx];
                        }
                        // Optional: Modify I according to modern interpretation
                        // self.i_reg += (x + 1) as u16;
                    }
                    // Fx65: Read registers V0 through Vx from memory starting at location I.
                    // I is modified afterwards in most modern interpreters (I = I + x + 1).
                    0x65 => {
                        // println!("EXEC: Fx65 - LD V{:X}, [I]", x);
                        let i = self.i_reg as usize;
                        if i + x >= RAM_SIZE {
                            eprintln!("Error: Register load (Fx65) out of bounds (I=0x{:X}, x={})!", self.i_reg, x);
                            return;
                        }
                        for idx in 0..=x {
                            self.v_reg[idx] = self.memory[i + idx];
                        }
                        // Optional: Modify I according to modern interpretation
                        // self.i_reg += (x + 1) as u16;
                    }
                    _ => eprintln!("Warning: Unknown FxNN opcode: 0x{:X}", opcode),
                }
            }
            // Catch-all for unknown first nibbles
            _ => eprintln!("Warning: Unknown opcode: 0x{:X}", opcode),
        }
    }

    /// Update the delay and sound timers. Should be called at 60Hz.
    fn update_timers(&mut self) {
        if self.delay_timer > 0 {
            self.delay_timer -= 1;
        }
        if self.sound_timer > 0 {
            // TODO: Trigger Beep sound here if sound_timer just became non-zero or while > 0
            // println!("BEEP!"); // Simple placeholder
            self.sound_timer -= 1;
        }
    }
}
