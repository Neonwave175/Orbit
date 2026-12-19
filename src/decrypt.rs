//
// Copyright 2026, Bhuvan Jeyaganesan
//
// Code licensed under GNU GPL v3

use crate::aes256::Xts256;
use crate::read;

/// Reads a single 512-byte sector from disk, decrypts it with XTS-AES-256
/// (using `sector_index` as the tweak), and returns the plaintext in memory
/// without modifying the disk.
pub fn decrypt_sector(sector_index: usize, key: &[u8; 64]) -> [u8; 512] {
    let xts = Xts256::new(key);
    let mut sector = read::read_sector(sector_index);
    xts.decrypt_sector(sector_index as u64, &mut sector);
    sector
}

/// Reads and decrypts multiple consecutive 512-byte sectors starting at
/// `start_sector` directly into `out`, leaving the disk untouched.
pub fn decrypt_into(start_sector: usize, key: &[u8; 64], out: &mut [[u8; 512]]) {
    let xts = Xts256::new(key);
    for (offset, dst) in out.iter_mut().enumerate() {
        let sector_index = start_sector + offset;
        let mut sector = read::read_sector(sector_index);
        xts.decrypt_sector(sector_index as u64, &mut sector);
        *dst = sector;
    }
}

/// Encrypts a plaintext 512-byte buffer in memory using XTS-AES-256 and
/// writes the ciphertext to `sector_index` on disk.
pub fn encrypt_sector(sector_index: usize, key: &[u8; 64], plaintext: &[u8; 512]) {
    let xts = Xts256::new(key);
    let mut buf = *plaintext;
    xts.encrypt_sector(sector_index as u64, &mut buf);
    read::write_sector(sector_index, &buf);
}
