//
// Copyright 2026, Bhuvan Jeyaganesan
//
// Code licensed under GNU GPL v3

use crate::decrypt;
use crate::read;

/// Encrypts a test message into sector 0, reads back the raw ciphertext
/// to confirm it's encrypted, then decrypts it into memory and prints it.
pub fn run() {
    // 64-byte XTS-AES-256 key (first 32 bytes = data key, second 32 bytes = tweak key).
    let key: [u8; 64] = core::array::from_fn(|i| i as u8);

    // Build a 512-byte plaintext block with our test message.
    let message = b"LunaCore XTS-AES-256 test: hello from sector 0!";
    let mut plaintext = [0u8; 512];
    plaintext[..message.len()].copy_from_slice(message);

    // 1. Encrypt in memory and write to sector 0 on disk.
    decrypt::encrypt_sector(0, &key, &plaintext);
    sel4::debug_println!("Wrote encrypted message to sector 0.");

    // 2. Read raw bytes from disk to confirm they are encrypted.
    let raw = read::read_sector(0);
    sel4::debug_println!("Raw encrypted bytes [0..16]: {:02x?}", &raw[..16]);

    // 3. Read and decrypt sector 0 back into memory (disk stays encrypted).
    let decrypted = decrypt::decrypt_sector(0, &key);
    assert_eq!(decrypted, plaintext, "decrypted sector did not match original!");

    let text = core::str::from_utf8(&decrypted[..message.len()])
        .expect("decrypted bytes are not valid UTF-8");
    sel4::debug_println!("Decrypted text: {}", text);
}
