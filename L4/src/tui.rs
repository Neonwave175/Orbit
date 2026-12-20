//
// Copyright 2026, Bhuvan Jeyaganesan
//
// Code licensed under GNU GPL v3

//! Minimal interactive serial TUI over the qemu-arm-virt PL011 UART (0x0900_0000).

use core::ptr;

use crate::policy;
use crate::read;
use crate::sha256;

const UART_DR_OFFSET: usize = 0x000;
const UART_FR_OFFSET: usize = 0x018;
const UART_FR_TXFF: u32 = 1 << 5;
const UART_FR_RXFE: u32 = 1 << 4;

const MAX_INPUT: usize = 128;
const MAX_SYSCALLS_INPUT: usize = 64;

struct Uart {
    base: usize,
}

impl Uart {
    fn put_byte(&self, b: u8) {
        unsafe {
            let fr = (self.base + UART_FR_OFFSET) as *const u32;
            let dr = (self.base + UART_DR_OFFSET) as *mut u8;
            while ptr::read_volatile(fr) & UART_FR_TXFF != 0 {
                core::hint::spin_loop();
            }
            ptr::write_volatile(dr, b);
        }
    }

    fn get_byte_blocking(&self) -> u8 {
        unsafe {
            let fr = (self.base + UART_FR_OFFSET) as *const u32;
            let dr = (self.base + UART_DR_OFFSET) as *const u8;
            while ptr::read_volatile(fr) & UART_FR_RXFE != 0 {
                core::hint::spin_loop();
            }
            ptr::read_volatile(dr)
        }
    }

    fn read_line<'a>(&self, prompt: &str, buf: &'a mut [u8; MAX_INPUT]) -> &'a str {
        sel4::debug_print!("{}", prompt);
        let mut len = 0usize;

        loop {
            let b = self.get_byte_blocking();
            match b {
                b'\r' | b'\n' => {
                    sel4::debug_println!();
                    break;
                }
                0x08 | 0x7f => {
                    if len > 0 {
                        len -= 1;
                        self.put_byte(0x08);
                        self.put_byte(b' ');
                        self.put_byte(0x08);
                    }
                }
                0x20..=0x7e => {
                    if len < buf.len() {
                        buf[len] = b;
                        len += 1;
                        self.put_byte(b);
                    }
                }
                _ => {}
            }
        }

        core::str::from_utf8(&buf[..len]).unwrap_or("").trim()
    }
}

/// Runs the interactive policy manager TUI forever.
pub fn run(uart_vaddr: usize, key: &[u8; 64]) -> ! {
    let uart = Uart { base: uart_vaddr };
    let mut line = [0u8; MAX_INPUT];

    sel4::debug_println!();
    sel4::debug_println!("========================================");
    sel4::debug_println!("   Orbit Policy Manager (XTS-AES-256)   ");
    sel4::debug_println!("========================================");

    loop {
        sel4::debug_println!();
        sel4::debug_println!("  1) Write policy for an app");
        sel4::debug_println!("  2) Read / look up policy for an app");
        sel4::debug_println!("  3) Check if a syscall is allowed");
        sel4::debug_println!("  4) Show disk info");

        let choice = uart.read_line("> ", &mut line);
        match choice {
            "1" => handle_write(&uart, key),
            "2" => handle_read(&uart, key),
            "3" => handle_check(&uart, key),
            "4" => {
                let sectors = read::sector_count();
                sel4::debug_println!(
                    "Disk: {} sectors ({} MiB), max syscall ID: {}",
                    sectors,
                    sectors / 2048,
                    policy::MAX_SYSCALL - 1
                );
            }
            "" => {}
            _ => sel4::debug_println!("Unknown option '{}'. Enter 1, 2, 3, or 4.", choice),
        }
    }
}

/// Parses a 64-character hex string (with optional `0x` prefix) into a 32-byte SHA-256 digest.
fn parse_hex_sha256(input: &str) -> Option<[u8; policy::HASH_LEN]> {
    let hex = input
        .strip_prefix("0x")
        .or_else(|| input.strip_prefix("0X"))
        .unwrap_or(input);
    if hex.len() != policy::HASH_LEN * 2 {
        return None;
    }

    let bytes = hex.as_bytes();
    let mut out = [0u8; policy::HASH_LEN];
    for i in 0..policy::HASH_LEN {
        let hi = hex_val(bytes[i * 2])?;
        let lo = hex_val(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

#[inline]
fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Prompts for either an app name (hashed with SHA-256) or a raw 64-char hex SHA-256 digest.
fn read_app_hash<'a>(
    uart: &Uart,
    buf: &'a mut [u8; MAX_INPUT],
) -> Option<(&'a str, [u8; policy::HASH_LEN])> {
    let input = uart.read_line("App name or 64-char hex SHA-256: ", buf);
    if input.is_empty() {
        sel4::debug_println!("Cancelled: input cannot be empty.");
        return None;
    }

    if let Some(hash) = parse_hex_sha256(input) {
        sel4::debug_println!("Using provided binary SHA-256.");
        Some((input, hash))
    } else {
        let hash = sha256::digest(input.as_bytes());
        Some((input, hash))
    }
}

fn handle_write(uart: &Uart, key: &[u8; 64]) {
    let mut app_buf = [0u8; MAX_INPUT];
    let Some((label, app_hash)) = read_app_hash(uart, &mut app_buf) else {
        return;
    };

    let mut sys_buf = [0u8; MAX_INPUT];
    let sys_input = uart.read_line("Allowed syscalls (comma-separated, e.g. 1,3,59): ", &mut sys_buf);

    let mut syscalls = [0usize; MAX_SYSCALLS_INPUT];
    let mut count = 0usize;

    for token in sys_input.split(',') {
        let tok = token.trim();
        if tok.is_empty() {
            continue;
        }
        match tok.parse::<usize>() {
            Ok(nr) if nr < policy::MAX_SYSCALL => {
                if count < syscalls.len() {
                    syscalls[count] = nr;
                    count += 1;
                } else {
                    sel4::debug_println!("Too many syscalls entered (max {}).", MAX_SYSCALLS_INPUT);
                    return;
                }
            }
            _ => {
                sel4::debug_println!(
                    "Invalid syscall '{}' (must be 0..{}).",
                    tok,
                    policy::MAX_SYSCALL
                );
                return;
            }
        }
    }

    match policy::write_by_hash(&app_hash, &syscalls[..count], key) {
        Ok(sector) => {
            sel4::debug_println!(
                "Saved encrypted policy for '{}' at sector {} ({} syscalls).",
                label,
                sector,
                count
            );
            sel4::debug_println!("SHA-256: {:02x?}", &app_hash[..8]);
        }
        Err(err) => sel4::debug_println!("Error saving policy: {}", err),
    }
}

fn handle_read(uart: &Uart, key: &[u8; 64]) {
    let mut app_buf = [0u8; MAX_INPUT];
    let Some((label, app_hash)) = read_app_hash(uart, &mut app_buf) else {
        return;
    };

    match policy::find_by_hash(&app_hash, key) {
        Some((sector, loaded)) => {
            sel4::debug_println!("Found policy for '{}' at sector {}.", label, sector);
            sel4::debug_print!("SHA-256: ");
            for b in &loaded.sha256 {
                sel4::debug_print!("{:02x}", b);
            }
            sel4::debug_println!();
            sel4::debug_print!("Allowed syscalls:");
            let mut any = false;
            for nr in 0..policy::MAX_SYSCALL {
                if loaded.is_syscall_allowed(nr) {
                    sel4::debug_print!(" {}", nr);
                    any = true;
                }
            }
            if !any {
                sel4::debug_print!(" (none)");
            }
            sel4::debug_println!();
        }
        None => sel4::debug_println!("No policy found for '{}'.", label),
    }
}

fn handle_check(uart: &Uart, key: &[u8; 64]) {
    let mut app_buf = [0u8; MAX_INPUT];
    let Some((label, app_hash)) = read_app_hash(uart, &mut app_buf) else {
        return;
    };

    let mut nr_buf = [0u8; MAX_INPUT];
    let nr_str = uart.read_line("Syscall number: ", &mut nr_buf);
    let Ok(nr) = nr_str.parse::<usize>() else {
        sel4::debug_println!("Invalid syscall number '{}'.", nr_str);
        return;
    };

    match policy::read_by_hash(&app_hash, key) {
        Some(loaded) => {
            if loaded.is_syscall_allowed(nr) {
                sel4::debug_println!("ALLOWED: '{}' may call syscall {}.", label, nr);
            } else {
                sel4::debug_println!("DENIED: '{}' may NOT call syscall {}.", label, nr);
            }
        }
        None => sel4::debug_println!("No policy found for '{}'.", label),
    }
}
