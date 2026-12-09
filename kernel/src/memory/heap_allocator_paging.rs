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
use crate::{
    memory::{
        frame_allocator::FRAME_ALLOCATOR,
        paging::{PAGE_SIZE, PAGE_TABLE},
    },
    serial_println,
};
use spin::Mutex;
use talc::{source::Claim, *};
use x86_64::structures::paging::{Page, PageTableFlags as flags};
use x86_64::{
    VirtAddr,
    structures::paging::{FrameAllocator, Mapper},
};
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

/*
************************************************************************************************************************
* Constants
************************************************************************************************************************
*/
pub const HIGHER_HALF_START: usize = 0xFFFF_8000_0000_0000;
pub const HEAP_OFFSET: usize = 64 * 1024 * 1024 * 1024 * 1024; // 64 TiB into the higher half

pub const HEAP_START: usize = HIGHER_HALF_START + HEAP_OFFSET;
pub const HEAP_SIZE: usize = 2 * 1024 * 1024; // 2 MiB
// pub const HEAP_SIZE_MAX: usize = 1 * 1024 * 1024 * 1024; // 1 GiB

const _: () = assert!(HEAP_START % (2 * 1024 * 1024) == 0); // huge-page-aligned start
// const _: () = assert!(HEAP_SIZE <= HEAP_SIZE_MAX);
const _: () = assert!(HEAP_SIZE % (4 * 1024) == 0); // page-aligned size
// const _: () = assert!(HEAP_SIZE_MAX % (2 * 1024 * 1024) == 0); // huge-page-aligned ceiling

/*
************************************************************************************************************************
* Statics
************************************************************************************************************************
*/

#[global_allocator]
static ALLOCATOR: TalcLock<Mutex<()>, Claim> =
    TalcLock::new(unsafe { Claim::new(VirtAddr::new(HEAP_START as u64).as_mut_ptr(), HEAP_SIZE) });

/*
************************************************************************************************************************
* Functions
************************************************************************************************************************
*/
/*
-----------------------------
* Initializer
-----------------------------
*/
pub fn init() {
    serial_println!("Initializing heap allocator ...");

    let mut page_table = PAGE_TABLE.get().expect("Page table not initialized").lock();
    let mut frame_allocator = FRAME_ALLOCATOR
        .get()
        .expect("Frame allocator not initialized")
        .lock();

    for address in (HEAP_START..HEAP_START + HEAP_SIZE).step_by(PAGE_SIZE) {
        let phys_frame = frame_allocator
            .allocate_frame()
            .expect("Failed to allocate frame for heap");
        let virt_addr = VirtAddr::new(address as u64);
        unsafe {
            page_table
                .map_to(
                    Page::containing_address(virt_addr),
                    phys_frame,
                    flags::PRESENT | flags::WRITABLE | flags::NO_EXECUTE,
                    &mut *frame_allocator,
                )
                .expect("Failed to map page")
                .flush();
        }
    }

    serial_println!("... heap allocator initialized!");
}

/*
************************************************************************************************************************
* Tests
************************************************************************************************************************
*/
