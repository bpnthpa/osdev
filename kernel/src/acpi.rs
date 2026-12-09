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
use crate::{serial_print, serial_println};
use acpi::{
    AcpiTables, Handler, PhysicalMapping,
    sdt::madt::{self},
};
use conquer_once::spin::OnceCell;
use core::ptr::NonNull;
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
* AcpiHandler
-----------------------------
*/
#[derive(Debug, Clone, Copy)]
pub struct AcpiConfig {
    pub rsdp_address: usize,
    pub physical_memory_offset: VirtAddr,
}

#[derive(Debug, Clone, Copy)]
pub struct AcpiHandler {
    physical_memory_offset: VirtAddr,
}

impl Handler for AcpiHandler {
    unsafe fn map_physical_region<T>(
        &self,
        physical_address: usize,
        size: usize,
    ) -> acpi::PhysicalMapping<Self, T> {
        PhysicalMapping {
            physical_start: physical_address,
            virtual_start: NonNull::new(
                (self.physical_memory_offset + physical_address as u64).as_mut_ptr(),
            )
            .unwrap(),
            region_length: size,
            mapped_length: size,
            handler: *self,
        }
    }

    fn unmap_physical_region<T>(region: &acpi::PhysicalMapping<Self, T>) {
        // nothing to do, since we never actually map anything ?
    }

    fn read_u8(&self, address: usize) -> u8 {
        todo!()
    }

    fn read_u16(&self, address: usize) -> u16 {
        todo!()
    }

    fn read_u32(&self, address: usize) -> u32 {
        todo!()
    }

    fn read_u64(&self, address: usize) -> u64 {
        todo!()
    }

    fn write_u8(&self, address: usize, value: u8) {
        todo!()
    }

    fn write_u16(&self, address: usize, value: u16) {
        todo!()
    }

    fn write_u32(&self, address: usize, value: u32) {
        todo!()
    }

    fn write_u64(&self, address: usize, value: u64) {
        todo!()
    }

    fn read_io_u8(&self, port: u16) -> u8 {
        todo!()
    }

    fn read_io_u16(&self, port: u16) -> u16 {
        todo!()
    }

    fn read_io_u32(&self, port: u16) -> u32 {
        todo!()
    }

    fn write_io_u8(&self, port: u16, value: u8) {
        todo!()
    }

    fn write_io_u16(&self, port: u16, value: u16) {
        todo!()
    }

    fn write_io_u32(&self, port: u16, value: u32) {
        todo!()
    }

    fn read_pci_u8(&self, address: acpi::PciAddress, offset: u16) -> u8 {
        todo!()
    }

    fn read_pci_u16(&self, address: acpi::PciAddress, offset: u16) -> u16 {
        todo!()
    }

    fn read_pci_u32(&self, address: acpi::PciAddress, offset: u16) -> u32 {
        todo!()
    }

    fn write_pci_u8(&self, address: acpi::PciAddress, offset: u16, value: u8) {
        todo!()
    }

    fn write_pci_u16(&self, address: acpi::PciAddress, offset: u16, value: u16) {
        todo!()
    }

    fn write_pci_u32(&self, address: acpi::PciAddress, offset: u16, value: u32) {
        todo!()
    }

    fn nanos_since_boot(&self) -> u64 {
        todo!()
    }

    fn stall(&self, microseconds: u64) {
        todo!()
    }

    fn sleep(&self, milliseconds: u64) {
        todo!()
    }
}

/*
************************************************************************************************************************
* Statics
************************************************************************************************************************
*/

pub static ACPI_TABLES: OnceCell<AcpiTables<AcpiHandler>> = OnceCell::uninit();

/*
************************************************************************************************************************
* Functions
************************************************************************************************************************
*/

/*
--------------------
* Initializer
--------------------
*/

pub fn init(acpi_config: AcpiConfig) {
    serial_print!("Initializing ACPI ");
    let acpi_handler = AcpiHandler {
        physical_memory_offset: acpi_config.physical_memory_offset,
    };

    ACPI_TABLES
        .try_init_once(|| unsafe {
            AcpiTables::from_rsdp(acpi_handler, acpi_config.rsdp_address)
                .expect("Could not get acpi tables")
        })
        .expect("Failed to set ACPI_TABLES");

    let acpi_tables = ACPI_TABLES.get().expect("Failed to get ACPI_TABLES");

    serial_print!("RSDP_Revision: {}", acpi_tables.rsdp_revision);
    serial_println!("");

    acpi_tables
        .table_headers()
        .for_each(|header| serial_print!(" {:?} ", header));
    serial_println!("");

    acpi_tables
        .table_entries()
        .for_each(|entry| serial_print!(" {:?} ", entry));
    serial_println!("");

    acpi_tables
        .find_table::<madt::Madt>()
        .expect("Failed to get MADT")
        .get()
        .entries()
        .for_each(|entry| serial_print!(" {:?} ", entry));
    serial_println!("");

    serial_println!(" ...[ok]");
}
