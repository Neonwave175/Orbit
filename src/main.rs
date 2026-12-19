// Copyright 2026, Bhuvan Jeyaganesan
// Code licensed under GNU GPL v3

#![no_std]
#![no_main]

use sel4_root_task::root_task;
mod decrypt;
mod read;

#[root_task]
fn main(_bootinfo: &sel4::BootInfoPtr) -> ! {
    read::init()
    sel4::debug_println!("Hello, World!");
    sel4::init_thread::suspend_self()
}
