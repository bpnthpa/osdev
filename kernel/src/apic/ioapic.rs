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

use crate::{acpi::ACPI_TABLES, serial_println};
use acpi::sdt::madt;
use conquer_once::spin::OnceCell;
use core::ptr::{read_volatile, write_volatile};
use modular_bitfield::prelude::*;
use x86_64::VirtAddr;

/*
************************************************************************************************************************
* Macros
************************************************************************************************************************
*/
macro_rules! read_reg {
    ($base:expr, $reg:expr, $t:ty) => {{
        write_volatile($base.as_mut_ptr(), $reg as $t);
        read_volatile(($base + 0x10).as_ptr::<$t>())
    }};
}

macro_rules! write_reg {
    ($base:expr, $reg:expr, $value:expr, $t:ty) => {{
        write_volatile($base.as_mut_ptr(), $reg as $t);
        write_volatile(($base + 0x10).as_mut_ptr(), $value as $t);
    }};
}

/*
************************************************************************************************************************
* Types
************************************************************************************************************************
*/

/*
--------------------
* RedirectionEntry
--------------------
*/

#[derive(Debug, Clone, Copy)]
#[repr(u32)]
enum RegisterIndex {
    IOAPICID = 0b00,
    IOAPICVER = 0x01,
    IOAPICARB = 0x02,
    IOREDTBL = 0x10,
}

#[derive(Specifier)]
#[bits = 3]
pub enum REDeliveryMode {
    Fixed = 0b000,
    LowestPriority = 0b001,
    SMI = 0b010,
    NMI = 0b100,
    INIT = 0b101,
    ExtINT = 0b111,
}
#[derive(Specifier)]
#[bits = 1]
pub enum REDestinationMode {
    Physical = 0b0,
    Logical = 0b1,
}

#[derive(Specifier)]
#[bits = 1]
pub enum REDeliveryStatus {
    Idle = 0b0,
    Pending = 0b1,
}

#[derive(Specifier)]
#[bits = 1]
pub enum REPolarity {
    High = 0b0,
    Low = 0b1,
}

#[derive(Specifier)]
#[bits = 1]
pub enum RETriggerMode {
    Edge = 0b0, // assume default
    Level = 0b1,
}

#[bitfield(bits = 64)]
pub struct RedirectionEntry {
    pub vector: B8,
    pub delivery_mode: REDeliveryMode,
    pub destination_mode: REDestinationMode,
    pub delivery_status: REDeliveryStatus,
    pub polarity: REPolarity,
    pub remote_irr: B1,
    pub trigger_mode: RETriggerMode,
    pub mask: bool,
    #[skip]
    __: B39,
    pub destination: B8, // apic id of CPU that you want to receive the interrupt from
}

/*
--------------------
* IOApic
--------------------
*/

#[derive(Debug, Clone, Copy)]
pub struct IOApic {
    id: u8,
    base: VirtAddr, // physical address of the IO APIC + PHYSICAL_MEMORY_OFFSET
    global_system_interrupt_base: u32,
    version: u8,
    max_redirection_entries: u8,
    arbitration_id: u8,
}

impl IOApic {
    pub fn new(physical_memory_offset: VirtAddr) -> Self {
        let io_apic_entry = ACPI_TABLES
            .get()
            .expect("ACPI tables must be initialized")
            .find_table::<madt::Madt>()
            .expect("Failed to get MADT")
            .get()
            .entries()
            // only first IO APIC is supported for now
            .find_map(|entry| match entry {
                madt::MadtEntry::IoApic(io_apic_entry) => Some(io_apic_entry),
                _ => None,
            })
            .expect("No IO APIC found")
            .clone();

        let id = io_apic_entry.io_apic_id;
        let base = physical_memory_offset + io_apic_entry.io_apic_address as u64;
        let global_system_interrupt_base = io_apic_entry.global_system_interrupt_base;

        let ioapicid = unsafe { read_reg!(base, RegisterIndex::IOAPICID as u32, u32) };
        let ioapicid = ((ioapicid >> 24) & 0xF) as u8;
        assert!(
            id == ioapicid,
            "IO APIC ID mismatch: expected madt:{}, got ioapicid:{}",
            id,
            ioapicid
        );

        let ioapicver = unsafe { read_reg!(base, RegisterIndex::IOAPICVER as u32, u32) };
        let version = (ioapicver & 0xFF) as u8;
        let max_redirection_entries = (((ioapicver >> 16) & 0xFF) + 1) as u8;

        let ioapicarb = unsafe { read_reg!(base, RegisterIndex::IOAPICARB as u32, u32) };
        let arbitration_id = ((ioapicarb >> 24) & 0xF) as u8;

        Self {
            id,
            base,
            global_system_interrupt_base,
            version,
            max_redirection_entries,
            arbitration_id,
        }
    }

    unsafe fn read_register(&self, index: u32) -> u32 {
        unsafe { read_reg!(self.base, index, u32) }
    }

    unsafe fn write_register(&self, index: u32, value: u32) {
        unsafe { write_reg!(self.base, index, value, u32) }
    }

    pub fn write_redirection_entry(&self, irq: u8, entry: RedirectionEntry) {
        let gsi = self.global_system_interrupt_base + irq as u32;
        assert!(
            gsi < self.max_redirection_entries as u32,
            "IRQ {} is out of range for IO APIC with {} redirection entries",
            irq,
            self.max_redirection_entries
        );

        let reg_irq = RegisterIndex::IOREDTBL as u32 + (gsi * 2);
        let entry = entry.into_bytes();
        let low = u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]);
        let high = u32::from_le_bytes([entry[4], entry[5], entry[6], entry[7]]);

        unsafe {
            self.write_register(reg_irq + 1, high);
            self.write_register(reg_irq, low);
        }
    }
}

/*
************************************************************************************************************************
* Statics
************************************************************************************************************************
*/
pub static IOAPIC: OnceCell<IOApic> = OnceCell::uninit();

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

pub fn init(physical_memory_offset: VirtAddr) {
    serial_println!("Initializing IO APIC...");
    IOAPIC
        .try_init_once(|| IOApic::new(physical_memory_offset))
        .expect("IOAPIC already initialized");
    serial_println!("{:#?}", IOAPIC.get().unwrap());

    serial_println!("IO APIC initialized!");
}

/*
************************************************************************************************************************
* Tests
************************************************************************************************************************
*/
