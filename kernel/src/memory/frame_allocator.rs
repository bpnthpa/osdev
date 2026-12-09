/*
************************************************************************************************************************
* Attributes
************************************************************************************************************************
*/

/*
************************************************************************************************************************
* Modules
************************************************************************************************************************
*/

/*
************************************************************************************************************************
* Imports
************************************************************************************************************************
*/
use bootloader_api::info::{MemoryRegion, MemoryRegionKind, MemoryRegions};
use conquer_once::spin::OnceCell;
use spin::Mutex;
use x86_64::PhysAddr;
use x86_64::structures::paging::{FrameAllocator, PhysFrame, Size4KiB};

use crate::serial_println;

/*
************************************************************************************************************************
* Macros
************************************************************************************************************************
*/

/*
************************************************************************************************************************
* Types
************************************************************************************************************************
*/

pub struct UsableFrames {
    regions: core::slice::Iter<'static, MemoryRegion>,
    current: Option<core::iter::StepBy<core::ops::Range<u64>>>,
}

impl Iterator for UsableFrames {
    type Item = PhysFrame<Size4KiB>;

    fn next(&mut self) -> Option<PhysFrame<Size4KiB>> {
        loop {
            if let Some(cur) = &mut self.current {
                if let Some(addr) = cur.next() {
                    return Some(PhysFrame::containing_address(PhysAddr::new(addr)));
                }
            }
            let region = self.regions.find(|r| r.kind == MemoryRegionKind::Usable)?;
            self.current = Some((region.start..region.end).step_by(4096));
        }
    }
}

pub struct BootInfoFrameAllocator {
    useable_frames_iter: UsableFrames,
}

impl BootInfoFrameAllocator {
    pub fn new(memory_regions: &'static MemoryRegions) -> Self {
        Self {
            useable_frames_iter: UsableFrames {
                regions: memory_regions.iter(),
                current: None,
            },
        }
    }
}

unsafe impl FrameAllocator<Size4KiB> for BootInfoFrameAllocator {
    fn allocate_frame(&mut self) -> Option<PhysFrame<Size4KiB>> {
        self.useable_frames_iter.next()
    }
}
/*
************************************************************************************************************************
* Statics
************************************************************************************************************************
*/
pub static FRAME_ALLOCATOR: OnceCell<Mutex<BootInfoFrameAllocator>> = OnceCell::uninit();
/*
************************************************************************************************************************
* Functions
************************************************************************************************************************
*/
/*
-----------------------------
* Interrupt Handlers, Initializer, Tests, Entry
-----------------------------
*/
/*
-----------------------------
* Entry
-----------------------------
*/
pub fn init(memory_regions: &'static MemoryRegions) {
    serial_println!("Initializing frame allocator...");
    let mut free_frames = 0.0;
    for entry in memory_regions.iter() {
        //  serial_println!("Memory Region {}: {:?}", i, entry);
        if entry.kind == bootloader_api::info::MemoryRegionKind::Usable {
            free_frames += (entry.end - entry.start) as f64 / 4096.0;
        }
    }
    serial_println!(
        "Useable Frames: {} [{} KiB]",
        free_frames,
        free_frames * 4096.0 / 1024.0
    );

    FRAME_ALLOCATOR
        .try_init_once(|| Mutex::new(BootInfoFrameAllocator::new(memory_regions)))
        .expect("Frame allocator already initialized");

    serial_println!("...Frame allocator initialized!");
}
/*
************************************************************************************************************************
* Tests
************************************************************************************************************************
*/
