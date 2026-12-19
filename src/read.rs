//
// Copyright 2026, Bhuvan Jeyaganesan
//
// Code licensed under GNU GPL v3

use core::ptr::NonNull;

use one_shot_mutex::sync::OneShotMutex;
use sel4_immediate_sync_once_cell::ImmediateSyncOnceCell;
use sel4_virtio_hal_impl::HalImpl;
use virtio_drivers::{
    device::blk::{SECTOR_SIZE, VirtIOBlk},
    transport::{
        DeviceType, Transport,
        mmio::{MmioTransport, VirtIOHeader},
    },
};

const VIRTIO_MMIO_SLOT_SIZE: usize = 0x200;
const VIRTIO_MMIO_NUM_SLOTS: usize = 32;

static DISK: ImmediateSyncOnceCell<OneShotMutex<VirtIOBlk<HalImpl, MmioTransport<'static>>>> =
    ImmediateSyncOnceCell::new();

/// Initializes the VirtIO HAL and scans the MMIO slots for a block device.
/// Call this once from `main` before using `sector_count` or `read_sector`.
pub fn init(
    mmio_base_vaddr: usize,
    dma_size: usize,
    dma_vaddr: usize,
    dma_paddr: usize,
) -> Result<(), &'static str> {
    HalImpl::init(dma_size, dma_vaddr, dma_paddr);

    for slot in 0..VIRTIO_MMIO_NUM_SLOTS {
        let slot_vaddr = mmio_base_vaddr + slot * VIRTIO_MMIO_SLOT_SIZE;
        let Some(header) = NonNull::new(slot_vaddr as *mut VirtIOHeader) else {
            continue;
        };

        let Ok(transport) = (unsafe { MmioTransport::new(header, VIRTIO_MMIO_SLOT_SIZE) }) else {
            continue;
        };

        if transport.device_type() == DeviceType::Block {
            let blk = VirtIOBlk::<HalImpl, MmioTransport>::new(transport)
                .map_err(|_| "failed to initialize VirtIOBlk")?;
            DISK.set(OneShotMutex::new(blk))
                .map_err(|_| "disk already initialized")?;
            return Ok(());
        }
    }

    Err("no virtio-blk device found")
}

/// Returns how many 512-byte sectors (chunks) exist on the disk.
pub fn sector_count() -> u64 {
    DISK.get()
        .expect("disk not initialized")
        .lock()
        .capacity()
}

/// Reads a single 512-byte sector by its 0-based index.
pub fn read_sector(sector: usize) -> [u8; SECTOR_SIZE] {
    let mut buf = [0u8; SECTOR_SIZE];
    DISK.get()
        .expect("disk not initialized")
        .lock()
        .read_blocks(sector, &mut buf)
        .expect("failed to read sector");
    buf
}

/// Writes a single 512-byte sector by its 0-based index.
pub fn write_sector(sector: usize, data: &[u8; SECTOR_SIZE]) {
    DISK.get()
        .expect("disk not initialized")
        .lock()
        .write_blocks(sector, data)
        .expect("failed to write sector");
}
