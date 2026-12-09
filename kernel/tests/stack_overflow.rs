// cargo ktest --test stack_overflow uefi
/*
************************************************************************************************************************
* Attributes
************************************************************************************************************************
*/
#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]
#![feature(custom_test_frameworks)]
#![test_runner(kernel::test_runner)]
#![reexport_test_harness_main = "test_main"]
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

use bootloader_api::{BootInfo, entry_point};
use core::panic::PanicInfo;
use core::ptr::read_volatile;
use kernel::qemu::{QemuExitCode, exit_qemu};
use kernel::{BOOTLOADER_CONFIG, serial_println};
use lazy_static::lazy_static;
use x86_64::structures::idt::{InterruptDescriptorTable, InterruptStackFrame};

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
* Statics
************************************************************************************************************************
*/

lazy_static! {
    static ref TEST_IDT: InterruptDescriptorTable = {
        let mut idt = InterruptDescriptorTable::new();
        unsafe {
            idt.double_fault
                .set_handler_fn(test_double_fault_handler) // custom handler for double fault to handle stack overflow
                .set_stack_index(kernel::gdt::DOUBLE_FAULT_IST_INDEX as u16);
        }
        idt
    };
}

/*
************************************************************************************************************************
* Functions
************************************************************************************************************************
*/
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    kernel::test_panic_handler(info)
}

pub fn init_test_idt() {
    TEST_IDT.load();
}

/*
-----------------------------
* Interrupt Handlers
-----------------------------
*/

extern "x86-interrupt" fn test_double_fault_handler(
    _stack_frame: InterruptStackFrame,
    _error_code: u64,
) -> ! {
    serial_println!("[ok]"); // stack overflow occurred, but we handled it
    exit_qemu(QemuExitCode::Success);
}

/*
-----------------------------
* Entry
-----------------------------
*/

fn kernel_main(_boot_info: &'static mut BootInfo) -> ! {
    kernel::gdt::init();
    init_test_idt();

    test_main();

    exit_qemu(QemuExitCode::Success);
}

entry_point!(kernel_main, config = &BOOTLOADER_CONFIG);

/*
************************************************************************************************************************
* Tests
************************************************************************************************************************
*/

#[allow(unconditional_recursion)]
fn stack_overflow() {
    stack_overflow(); // recursive call
    unsafe { read_volatile(0 as *const u8) }; // prevent tail recursion optimizations (tail call elimination)
}

#[test_case]
fn stack_overflow_should_not_boot_loop() {
    stack_overflow();
}
