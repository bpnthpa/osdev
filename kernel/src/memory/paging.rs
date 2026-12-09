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

/*
************************************************************************************************************************
* Macros
************************************************************************************************************************
*/

use conquer_once::spin::OnceCell;
use spin::Mutex;
use x86_64::{
    PhysAddr, VirtAddr,
    registers::control::{Cr2, Cr3},
    structures::{
        idt::InterruptStackFrame,
        paging::{OffsetPageTable, PageTable, PageTableFlags},
    },
};

use crate::{serial_print, serial_println};

/*
************************************************************************************************************************
* Constants
************************************************************************************************************************
*/
pub const PAGE_SIZE: usize = 4096;
pub const ENTRY_SIZE: usize = 8;
pub const PAGE_TABLE_LEVELS: usize = 4; // 4 = standard, 5 = LA57
pub const PAGE_TABLE_NUM_ENTRIES: usize = PAGE_SIZE / ENTRY_SIZE;

/*
************************************************************************************************************************
* Types
************************************************************************************************************************
*/

/*
************************************************************************************************************************
* Statics
************************************************************************************************************************
*/
pub static PAGE_TABLE: OnceCell<Mutex<OffsetPageTable<'static>>> = OnceCell::uninit();

/*
************************************************************************************************************************
* Functions
************************************************************************************************************************
*/

pub fn get_page_table_start_address() -> usize {
    let cr3 = Cr3::read();
    serial_println!("CR3: {:#?}", cr3);
    let start_address = cr3.0.start_address().as_u64() as usize;
    start_address
}

/*
-----------------------------
* Interrupt Handlers
-----------------------------
*/

pub extern "x86-interrupt" fn page_fault_handler(
    stack_frame: InterruptStackFrame,
    error_code: x86_64::structures::idt::PageFaultErrorCode,
) {
    let faulting_address = Cr2::read().unwrap(); // read the CR2 register to get the faulting address
    panic!(
        "EXCEPTION: PAGE FAULT ({:?})\n{:#?}\n Faulting address: {:?}",
        error_code, stack_frame, faulting_address
    );
}

/*
-----------------------------
* Initializer
-----------------------------
*/

#[allow(unused)]
fn print_page_table_recursively(
    phy_address: PhysAddr,
    physical_memory_offset: VirtAddr,
    level: usize,
) {
    if level < 1 || level > PAGE_TABLE_LEVELS {
        return;
    }
    let virt_address = physical_memory_offset + phy_address.as_u64();
    let page_table_ptr = virt_address.as_mut_ptr::<PageTable>();
    let page_table = unsafe { &*page_table_ptr };

    for (i, entry) in page_table.iter().enumerate() {
        if entry.is_unused() {
            continue;
        }

        for _ in 0..(4 - level) {
            serial_print!("  ");
        }
        serial_println!("Level {} Table Entry {}: {:?}", level, i, entry);

        if level > 1 && !entry.flags().contains(PageTableFlags::HUGE_PAGE) {
            print_page_table_recursively(entry.addr(), physical_memory_offset, level - 1);
        }
    }
}

pub fn init(physical_memory_offset: VirtAddr) {
    serial_println!("Initializing paging...");

    let cr3 = Cr3::read();
    // serial_println!("CR3: {:#?}", cr3);
    let start_address = cr3.0.start_address().as_u64() as usize;

    // print_page_table_recursively(
    //     PhysAddr::new(start_address as u64),
    //     physical_memory_offset,
    //     PAGE_TABLE_LEVELS,
    // );

    let virt_table_start = physical_memory_offset + start_address as u64;

    let page_table_ptr = virt_table_start.as_mut_ptr::<PageTable>();

    let level_4_table = unsafe { &mut *page_table_ptr };

    let offset_page_table = unsafe { OffsetPageTable::new(level_4_table, physical_memory_offset) };

    PAGE_TABLE
        .try_init_once(|| Mutex::new(offset_page_table))
        .expect("Page Table init failed!");

    serial_println!("...Paging initialized!");
}

/*
************************************************************************************************************************
* Tests
************************************************************************************************************************
*/
