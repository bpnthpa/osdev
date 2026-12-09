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
use crate::acpi::ACPI_TABLES;
use crate::apic::ioapic::{IOAPIC, REPolarity, RETriggerMode, RedirectionEntry};
use crate::apic::lapic::LAPIC;
use crate::apic::lapic::registers::SIVR;
use crate::gdt;
use crate::keyboard::{flush_keyboard_buffer, keyboard_interrupt_handler};
use crate::memory::paging::page_fault_handler;
use crate::timer::apic::apic_timer_handler;
use crate::{serial_print, serial_println};
use acpi::sdt::madt::{InterruptSourceOverrideEntry, Madt, MadtEntry};
use lazy_static::lazy_static;
use modular_bitfield::specifiers::B12;
use modular_bitfield::{Specifier, bitfield};
use x86_64::structures::idt::InterruptDescriptorTable;
use x86_64::structures::idt::InterruptStackFrame;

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
* Interrupt Source Override
-----------------------------
*/
#[derive(Debug, Clone, Copy)]
#[repr(u8)]
pub enum InterruptIndex {
    ApicTimer = 0x20, // 32
    Keyboard = 0x21,  // 33
    Spurious = 0xFF,  // 255
}

#[derive(Specifier)]
#[bits = 2]
pub enum ISOPolarity {
    Bus = 0b00,
    High = 0b01,
    Low = 0b11,
}
#[derive(Specifier)]
#[bits = 2]
pub enum ISOTriggerMode {
    Bus = 0b00,
    Edge = 0b01,
    Level = 0b11,
}

#[bitfield(bits = 16)]
pub struct ISOFlags {
    #[bits = 2]
    pub polarity: ISOPolarity,
    #[bits = 2]
    pub trigger_mode: ISOTriggerMode,
    #[skip]
    #[bits = 12]
    __: B12,
}

/*
************************************************************************************************************************
* Statics
************************************************************************************************************************
*/
lazy_static! {
    static ref IDT: InterruptDescriptorTable = {
        let mut idt = InterruptDescriptorTable::new();

        idt.breakpoint.set_handler_fn(breakpoint_handler);
        idt.page_fault.set_handler_fn(page_fault_handler);

        idt[InterruptIndex::ApicTimer as u8].set_handler_fn(apic_timer_handler);
        idt[InterruptIndex::Keyboard as u8].set_handler_fn(keyboard_interrupt_handler);
        idt[InterruptIndex::Spurious as u8].set_handler_fn(spurious_interrupt_handler);

        idt.general_protection_fault
            .set_handler_fn(general_protection_fault_handler);
        unsafe {
            idt.double_fault
                .set_handler_fn(double_fault_handler)
                .set_stack_index(gdt::DOUBLE_FAULT_IST_INDEX as u16);
        }
        idt
    };
}

/*
************************************************************************************************************************
* Functions
************************************************************************************************************************
*/

pub fn eoi() {
    unsafe {
        LAPIC.get().expect("LAPIC not initialized").eoi();
    }
}

fn get_iso_for_irq(irq: u8) -> Option<InterruptSourceOverrideEntry> {
    ACPI_TABLES
        .get()
        .expect("ACPI_TABLES get failed")
        .find_table::<Madt>()
        .expect("MADT find failed")
        .get()
        .entries()
        .find_map(|entry| match entry {
            MadtEntry::InterruptSourceOverride(iso) => {
                if iso.irq == irq {
                    Some(*iso)
                } else {
                    None
                }
            }
            _ => None,
        })
}

pub fn enable_keyboard_irq() {
    serial_println!("Enabling keyboard IRQ...");
    let irq = 1;
    let redirection_entry;
    match get_iso_for_irq(irq) {
        Some(iso) => {
            let flags = ISOFlags::from_bytes(iso.flags.to_le_bytes());
            redirection_entry = RedirectionEntry::new()
                .with_vector(InterruptIndex::Keyboard as u8)
                .with_delivery_mode(crate::apic::ioapic::REDeliveryMode::Fixed)
                .with_destination_mode(crate::apic::ioapic::REDestinationMode::Physical)
                .with_delivery_status(crate::apic::ioapic::REDeliveryStatus::Idle)
                .with_polarity(match flags.polarity() {
                    ISOPolarity::High | ISOPolarity::Bus => REPolarity::High,
                    ISOPolarity::Low => REPolarity::Low,
                })
                .with_trigger_mode(match flags.trigger_mode() {
                    ISOTriggerMode::Edge | ISOTriggerMode::Bus => RETriggerMode::Edge,
                    ISOTriggerMode::Level => RETriggerMode::Level,
                })
                .with_mask(false) // mask until we finish configuring
                .with_destination(0); // CPU 0
        }
        None => {
            redirection_entry = RedirectionEntry::new()
                .with_vector(InterruptIndex::Keyboard as u8)
                .with_delivery_mode(crate::apic::ioapic::REDeliveryMode::Fixed)
                .with_destination_mode(crate::apic::ioapic::REDestinationMode::Physical)
                .with_delivery_status(crate::apic::ioapic::REDeliveryStatus::Idle)
                .with_polarity(REPolarity::High)
                .with_trigger_mode(RETriggerMode::Edge)
                .with_mask(false) // mask until we finish configuring
                .with_destination(0); // CPU 0
        }
    }

    IOAPIC
        .get()
        .expect("IOAPIC get failed")
        .write_redirection_entry(irq, redirection_entry);

    serial_println!("Keyboard IRQ initialized...[ok]");
}

pub fn enable_apic() {
    serial_print!("Enabling APIC interrupts");

    unsafe {
        LAPIC.get().expect("LAPIC not initialized").set_sivr(
            SIVR::new()
                .with_vector(InterruptIndex::Spurious as u8)
                .with_apic_enable(true),
        )
    }
    // serial_println!(" Msr SVR {:#018X}", msr_sivr.read());
    serial_println!("...[ok]");
}

/*
--------------------
* Interrupt Handlers
--------------------
*/

extern "x86-interrupt" fn spurious_interrupt_handler(stack_frame: InterruptStackFrame) {
    serial_println!("EXCEPTION: SPURIOUS INTERRUPT\n{:#?}", stack_frame);
    eoi();
}
extern "x86-interrupt" fn breakpoint_handler(stack_frame: InterruptStackFrame) {
    serial_println!("EXCEPTION: BREAKPOINT\n{:#?}", stack_frame);
}

extern "x86-interrupt" fn general_protection_fault_handler(
    stack_frame: InterruptStackFrame,
    error_code: u64,
) {
    panic!(
        "EXCEPTION: GENERAL PROTECTION FAULT (error code {:#x})\n{:#?}",
        error_code, stack_frame
    );
}

extern "x86-interrupt" fn double_fault_handler(
    stack_frame: InterruptStackFrame,
    error_code: u64,
) -> ! {
    panic!(
        "EXCEPTION: DOUBLE FAULT (error code {:#x})\n{:#?}",
        error_code, stack_frame
    );
}

/*
-----------------------------
* Initializer
-----------------------------
*/

pub fn init() {
    IDT.load();
    enable_keyboard_irq();
    enable_apic();
}

/*
************************************************************************************************************************
* Tests
************************************************************************************************************************
*/

#[cfg(test)]
#[test_case]
fn test_breakpoint_exception() {
    // invoke a breakpoint exception
    x86_64::instructions::interrupts::int3();
}
