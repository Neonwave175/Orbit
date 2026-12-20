// Copyright 2026, Bhuvan Jeyaganesan
// Code licensed under GNU GPL v3

#![no_std]
#![no_main]

use core::ptr;

use sel4::CapTypeForObjectOfFixedSize;
use sel4_root_task::root_task;

mod aes256;
mod decrypt;
mod policy;
mod read;
mod sha256;
mod tui;

const GRANULE_SIZE: usize = sel4::FrameObjectType::GRANULE.bytes();

// On qemu-arm-virt:
// - PL011 UART lives at 0x0900_0000 (1 page).
// - 32 VirtIO MMIO slots (0x200 bytes each) span 0x0a00_0000..0x0a00_4000 (4 pages).
const UART_BASE_PADDR: usize = 0x0900_0000;
const UART_PAGES: usize = 1;

const VIRTIO_MMIO_BASE_PADDR: usize = 0x0a00_0000;
const VIRTIO_MMIO_PAGES: usize = 4;

// 64 KiB of physically contiguous RAM for VirtIO queues and bounce buffers.
const DMA_PAGES: usize = 16;
const DMA_SIZE: usize = DMA_PAGES * GRANULE_SIZE;

#[repr(C, align(4096))]
struct UartPlaceholder([u8; UART_PAGES * GRANULE_SIZE]);

#[repr(C, align(4096))]
struct MmioPlaceholder([u8; VIRTIO_MMIO_PAGES * GRANULE_SIZE]);

#[repr(C, align(4096))]
struct DmaPlaceholder([u8; DMA_SIZE]);

static mut UART_PLACEHOLDER: UartPlaceholder = UartPlaceholder([0; UART_PAGES * GRANULE_SIZE]);
static mut MMIO_PLACEHOLDER: MmioPlaceholder =
    MmioPlaceholder([0; VIRTIO_MMIO_PAGES * GRANULE_SIZE]);
static mut DMA_PLACEHOLDER: DmaPlaceholder = DmaPlaceholder([0; DMA_SIZE]);

#[root_task(heap_size = 1024 * 64)]
fn main(bootinfo: &sel4::BootInfoPtr) -> ! {
    let mut empty_slots = bootinfo
        .empty()
        .range()
        .map(sel4::init_thread::Slot::from_index);

    // Map UART (0x0900_0000) before VirtIO MMIO (0x0a00_0000) in case they share a device untyped.
    let uart_vaddr = map_mmio_pages(
        bootinfo,
        &mut empty_slots,
        UART_BASE_PADDR,
        UART_PAGES,
        ptr::addr_of!(UART_PLACEHOLDER) as usize,
    );
    let mmio_base_vaddr = map_mmio_pages(
        bootinfo,
        &mut empty_slots,
        VIRTIO_MMIO_BASE_PADDR,
        VIRTIO_MMIO_PAGES,
        ptr::addr_of!(MMIO_PLACEHOLDER) as usize,
    );
    let (dma_vaddr, dma_paddr, dma_size) = alloc_dma_region(bootinfo, &mut empty_slots);

    read::init(mmio_base_vaddr, dma_size, dma_vaddr, dma_paddr)
        .expect("failed to initialize virtio-blk");

    sel4::debug_println!(
        "virtio-blk ready: {} sectors ({} MiB)",
        read::sector_count(),
        read::sector_count() / 2048
    );

    // 64-byte XTS-AES-256 key (replace with your real key provisioning later).
    let key: [u8; 64] = core::array::from_fn(|i| i as u8);

    tui::run(uart_vaddr, &key);
}

fn map_mmio_pages(
    bootinfo: &sel4::BootInfo,
    empty_slots: &mut impl Iterator<Item = sel4::init_thread::Slot>,
    target_paddr: usize,
    num_pages: usize,
    placeholder_vaddr: usize,
) -> usize {
    let (device_ut_ix, device_ut_desc) = bootinfo
        .untyped_list()
        .iter()
        .enumerate()
        .find(|(_i, desc)| {
            desc.is_device()
                && (desc.paddr()..(desc.paddr() + (1 << desc.size_bits())))
                    .contains(&target_paddr)
        })
        .expect("no device untyped covering target MMIO address");

    let device_ut_cap = bootinfo.untyped().index(device_ut_ix).cap();

    trim_untyped(
        device_ut_cap,
        device_ut_desc.paddr(),
        target_paddr,
        empty_slots.next().unwrap(),
        empty_slots.next().unwrap(),
    );

    let first_slot = empty_slots.next().unwrap();
    for _ in 1..num_pages {
        empty_slots.next().unwrap();
    }

    device_ut_cap
        .untyped_retype(
            &sel4::cap_type::Granule::object_blueprint(),
            &sel4::init_thread::slot::CNODE
                .cap()
                .absolute_cptr_for_self(),
            first_slot.index(),
            num_pages,
        )
        .expect("failed to retype MMIO frames");

    let base_vaddr = unmap_placeholder_pages(bootinfo, placeholder_vaddr, num_pages);

    for i in 0..num_pages {
        let frame_cap =
            sel4::init_thread::Slot::<sel4::cap_type::Granule>::from_index(first_slot.index() + i)
                .cap();
        frame_cap
            .frame_map(
                sel4::init_thread::slot::VSPACE.cap(),
                base_vaddr + i * GRANULE_SIZE,
                sel4::CapRights::read_write(),
                sel4::VmAttributes::default(),
            )
            .expect("failed to map MMIO frame");
    }

    base_vaddr
}

fn alloc_dma_region(
    bootinfo: &sel4::BootInfo,
    empty_slots: &mut impl Iterator<Item = sel4::init_thread::Slot>,
) -> (usize, usize, usize) {
    let kernel_ut = find_largest_kernel_untyped(bootinfo);

    let first_slot = empty_slots.next().unwrap();
    for _ in 1..DMA_PAGES {
        empty_slots.next().unwrap();
    }

    kernel_ut
        .untyped_retype(
            &sel4::cap_type::Granule::object_blueprint(),
            &sel4::init_thread::slot::CNODE
                .cap()
                .absolute_cptr_for_self(),
            first_slot.index(),
            DMA_PAGES,
        )
        .expect("failed to retype DMA frames");

    let base_vaddr =
        unmap_placeholder_pages(bootinfo, ptr::addr_of!(DMA_PLACEHOLDER) as usize, DMA_PAGES);

    for i in 0..DMA_PAGES {
        let frame_cap =
            sel4::init_thread::Slot::<sel4::cap_type::Granule>::from_index(first_slot.index() + i)
                .cap();
        frame_cap
            .frame_map(
                sel4::init_thread::slot::VSPACE.cap(),
                base_vaddr + i * GRANULE_SIZE,
                sel4::CapRights::read_write(),
                sel4::VmAttributes::default(),
            )
            .expect("failed to map DMA frame");
    }

    let first_frame_cap =
        sel4::init_thread::Slot::<sel4::cap_type::Granule>::from_index(first_slot.index()).cap();
    let paddr = first_frame_cap
        .frame_get_address()
        .expect("failed to query DMA physical address");

    (base_vaddr, paddr, DMA_SIZE)
}

fn find_largest_kernel_untyped(bootinfo: &sel4::BootInfo) -> sel4::cap::Untyped {
    let (ut_ix, _desc) = bootinfo
        .untyped_list()
        .iter()
        .enumerate()
        .filter(|(_i, desc)| !desc.is_device())
        .max_by_key(|(_i, desc)| desc.size_bits())
        .expect("no kernel untyped memory found");

    bootinfo.untyped().index(ut_ix).cap()
}

fn trim_untyped(
    ut: sel4::cap::Untyped,
    ut_paddr: usize,
    target_paddr: usize,
    free_slot_a: sel4::init_thread::Slot,
    free_slot_b: sel4::init_thread::Slot,
) {
    let rel_a = sel4::init_thread::slot::CNODE
        .cap()
        .absolute_cptr(free_slot_a.cptr());
    let rel_b = sel4::init_thread::slot::CNODE
        .cap()
        .absolute_cptr(free_slot_b.cptr());
    let mut cur_paddr = ut_paddr;
    while cur_paddr != target_paddr {
        let size_bits = (target_paddr - cur_paddr).ilog2().try_into().unwrap();
        ut.untyped_retype(
            &sel4::ObjectBlueprint::Untyped { size_bits },
            &sel4::init_thread::slot::CNODE
                .cap()
                .absolute_cptr_for_self(),
            free_slot_b.index(),
            1,
        )
        .unwrap();
        rel_a.delete().unwrap();
        rel_a.move_(&rel_b).unwrap();
        cur_paddr += 1 << size_bits;
    }
}

fn unmap_placeholder_pages(bootinfo: &sel4::BootInfo, base_addr: usize, num_pages: usize) -> usize {
    for i in 0..num_pages {
        get_user_image_frame_slot(bootinfo, base_addr + i * GRANULE_SIZE)
            .cap()
            .frame_unmap()
            .unwrap();
    }
    base_addr
}

fn get_user_image_frame_slot(
    bootinfo: &sel4::BootInfo,
    addr: usize,
) -> sel4::init_thread::Slot<sel4::cap_type::Granule> {
    unsafe extern "C" {
        static __executable_start: usize;
    }
    let user_image_addr = ptr::addr_of!(__executable_start) as usize;
    bootinfo
        .user_image_frames()
        .index(addr / GRANULE_SIZE - user_image_addr / GRANULE_SIZE)
}
