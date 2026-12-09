// cargo ktest --bin kernel  uefi
/*
************************************************************************************************************************
* Attributes
************************************************************************************************************************
*/
#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(kernel::test_runner)]
#![reexport_test_harness_main = "test_main"]
/*
************************************************************************************************************************
* Modules
************************************************************************************************************************
*/
extern crate alloc;

/*
************************************************************************************************************************
* Imports
************************************************************************************************************************
*/

use bootloader_api::{BootInfo, entry_point};
use core::panic::PanicInfo;
use kernel::BOOTLOADER_CONFIG;
use kernel::executor::Executor;
use kernel::executor::task::Task;
use kernel::qemu::{QemuExitCode, exit_qemu};
use kernel::tasks::keyboard::handle_keypresses;
use kernel::timer::apic::APIC_TIMER;
use kernel::{hlt_loop, println, serial_println};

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

/*
************************************************************************************************************************
* Functions
************************************************************************************************************************
*/

/// This function is called on panic.
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    serial_println!("PANIC: {}", info);
    exit_qemu(QemuExitCode::Failed);
}

/*
-----------------------------
* Entry
-----------------------------
*/

fn kernel_main(boot_info: &'static mut BootInfo) -> ! {
    serial_println!("Entered kernel with boot info: {boot_info:?}");
    serial_println!("\n=(^.^)= meow\n\n");

    kernel::init(boot_info);

    println!("Hello World from the kernel!");
    serial_println!("arming APIC timer for 1000ms");
    APIC_TIMER
        .lock()
        .arm(kernel::timer::apic::ApicTimerMode::Periodic, 1000);

    // as before
    #[cfg(test)]
    test_main();

    serial_println!("It did not crash!");

    let mut executor = Executor::new();
    executor.spawn(Task::new(handle_keypresses()));
    executor.run();

    hlt_loop();

    // exit_qemu(QemuExitCode::Success);
}
entry_point!(kernel_main, config = &BOOTLOADER_CONFIG);

/*
************************************************************************************************************************
* Tests
************************************************************************************************************************
*/
#[test_case]
fn trivial_assertion() {
    assert_eq!(1, 1);
}
