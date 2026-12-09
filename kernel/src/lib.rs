/*
************************************************************************************************************************
* Attributes
************************************************************************************************************************
*/
#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]
#![cfg_attr(test, feature(custom_test_frameworks))]
#![cfg_attr(test, test_runner(crate::test_runner))]
#![cfg_attr(test, reexport_test_harness_main = "test_main")]

/*
************************************************************************************************************************
* Modules
************************************************************************************************************************
*/
pub mod acpi;
pub mod apic;
pub mod executor;
pub mod frame_buffer;
pub mod gdt;
pub mod interrupts;
pub mod keyboard;
pub mod memory;
pub mod qemu;
pub mod serial;
pub mod tasks;
pub mod timer;

/*
************************************************************************************************************************
* Imports
************************************************************************************************************************
*/
use crate::acpi::AcpiConfig;
use bootloader_api::BootInfo;
use bootloader_api::config::Mapping;
use core::panic::PanicInfo;
use qemu::{QemuExitCode, exit_qemu};
use x86_64::VirtAddr;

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
-----------------------------
* Testable
-----------------------------
*/
/// A test that prints its name before running and "[ok]" after.
pub trait Testable {
    fn run(&self);
}

impl<T: Fn()> Testable for T {
    fn run(&self) {
        serial_print!("{}...\t", core::any::type_name::<T>()); // func name
        self(); // func run
        serial_println!("[ok]");
    }
}

/*
************************************************************************************************************************
* Statics
************************************************************************************************************************
*/

pub const BOOTLOADER_CONFIG: bootloader_api::BootloaderConfig = {
    let mut config = bootloader_api::BootloaderConfig::new_default();
    // config.kernel_stack_size = 100 * 1024; // 100 KiB
    config.mappings.physical_memory = Option::Some(Mapping::Dynamic); // dynamic mapping of physical memory
    config
};
/*
************************************************************************************************************************
* Functions
************************************************************************************************************************
*/
pub fn hlt_loop() -> ! {
    loop {
        x86_64::instructions::hlt();
    }
}

/*
-----------------------------
* Initializer
-----------------------------
*/
pub fn init(boot_info: &'static mut BootInfo) {
    let physical_memory_offset = VirtAddr::new(
        boot_info
            .physical_memory_offset
            .take()
            .expect("Physical memory offset not available"),
    );

    frame_buffer::init(
        boot_info
            .framebuffer
            .take()
            .expect("Framebuffer not available"),
    );

    gdt::init();

    acpi::init(AcpiConfig {
        rsdp_address: boot_info
            .rsdp_addr
            .take()
            .expect("RSDP address not available") as usize,
        physical_memory_offset,
    });

    apic::init(physical_memory_offset);

    interrupts::init();

    timer::init();

    keyboard::init();

    memory::init(physical_memory_offset, &boot_info.memory_regions);

    x86_64::instructions::interrupts::enable();
}

/*
************************************************************************************************************************
* Tests
************************************************************************************************************************
*/

/*
-----------------------------
* Setup
-----------------------------
*/

pub fn test_runner(tests: &[&dyn Testable]) {
    serial_println!("Running {} tests", tests.len());
    for test in tests {
        // test_cases
        test.run(); // run test
    }
    exit_qemu(QemuExitCode::Success);
}

pub fn test_panic_handler(info: &PanicInfo) -> ! {
    serial_println!("[failed]\n");
    serial_println!("Error: {}\n", info);
    exit_qemu(QemuExitCode::Failed);
    // loop {}
}

#[cfg(test)]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    test_panic_handler(info)
}

#[cfg(test)]
fn test_kernel_main(boot_info: &'static mut BootInfo) -> ! {
    init(boot_info);
    test_main();
    exit_qemu(QemuExitCode::Success);
}

#[cfg(test)]
bootloader_api::entry_point!(test_kernel_main);

/*
-----------------------------
* Cases
-----------------------------
*/
