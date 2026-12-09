/*
************************************************************************************************************************
* Modules
************************************************************************************************************************
*/
pub mod registers;

/*
************************************************************************************************************************
* Imports
************************************************************************************************************************
*/
use crate::serial_println;
use conquer_once::spin::OnceCell;
use pic8259::ChainedPics;
use raw_cpuid::CpuId;
use registers::*;
use x86_64::{
    VirtAddr,
    registers::model_specific::{ApicBase, ApicBaseFlags},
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
--------------------
* Lapic
--------------------
*/

pub enum Lapic {
    Xapic(VirtAddr),
    X2apic,
}

impl Lapic {
    pub unsafe fn read_register(&self, reg: RegisterOffset) -> u32 {
        match self {
            Lapic::Xapic(base) => unsafe {
                (*base + reg.as_xapic_offset().into())
                    .as_ptr::<u32>()
                    .read_volatile()
            },
            Lapic::X2apic => unsafe { reg.as_x2apic_msr().read() as u32 },
        }
    }

    pub unsafe fn write_register(&self, reg: RegisterOffset, value: u32) {
        match self {
            Lapic::Xapic(base) => unsafe {
                (*base + reg.as_xapic_offset().into())
                    .as_mut_ptr::<u32>()
                    .write_volatile(value);
            },
            Lapic::X2apic => unsafe { reg.as_x2apic_msr().write(value as u64) },
        }
    }

    pub unsafe fn eoi(&self) {
        unsafe { self.write_register(RegisterOffset::EOIR, 0) };
    }

    pub unsafe fn set_sivr(&self, sivr: SIVR) {
        unsafe {
            self.write_register(RegisterOffset::SIVR, sivr.into());
        };
    }

    pub unsafe fn get_sivr(&self) -> u32 {
        unsafe { self.read_register(RegisterOffset::SIVR) }
    }

    pub unsafe fn set_dcrt(&self, dcr: DCRT) {
        unsafe { self.write_register(RegisterOffset::DCRT, dcr.into()) };
    }

    pub unsafe fn get_dcrt(&self) -> DCRT {
        unsafe { DCRT::from(self.read_register(RegisterOffset::DCRT)) }
    }

    pub unsafe fn set_icrt(&self, icrt: ICRT) {
        unsafe { self.write_register(RegisterOffset::ICRT, icrt.into()) };
    }

    pub unsafe fn get_ccrt(&self) -> CCRT {
        unsafe { CCRT::from(self.read_register(RegisterOffset::CCRT)) }
    }

    pub unsafe fn set_lvtt(&self, lvttr: LVTTR) {
        unsafe { self.write_register(RegisterOffset::LVTTR, lvttr.into()) };
    }
}

/*
************************************************************************************************************************
* Statics
************************************************************************************************************************
*/
const PIC_1_OFFSET: u8 = 0x20;
pub static LAPIC: OnceCell<Lapic> = OnceCell::uninit();

/*
************************************************************************************************************************
* Functions
************************************************************************************************************************
*/

pub fn has_x2apic() -> bool {
    let cpu_id = CpuId::new();
    // serial_println!("{:#?}", cpu_id.get_feature_info().unwrap());
    cpu_id.get_feature_info().unwrap().has_x2apic()
}

pub fn disable_pic() {
    serial_println!("Disabling PIC...");
    let mut chained_pics = unsafe { ChainedPics::new_contiguous(PIC_1_OFFSET) };
    unsafe {
        chained_pics.disable();
        // serial_println!("PIC masks: {:#?}", chained_pics.read_masks());
    }
    assert!(
        unsafe { chained_pics.read_masks() } == [0xFF, 0xFF],
        "PIC not disabled"
    );
    serial_println!("PIC disabled...[ok]");
}

/*
-----------------------------
* Initializer
-----------------------------
*/
pub fn init(physical_memory_offset: VirtAddr) {
    let (phys_frame, apic_base_flags) = ApicBase::read();
    serial_println!(
        "APIC base physical frame: {:#?}, flags: {:#?}",
        phys_frame,
        apic_base_flags
    );

    assert!(
        apic_base_flags.contains(ApicBaseFlags::LAPIC_ENABLE),
        "Local APIC not enabled by firmware"
    );
    serial_println!("LAPIC enabled...[ok]");

    disable_pic();

    let lapic = if !has_x2apic() {
        serial_println!("CPU does not support x2APIC! Will fall back to xAPIC mode.");

        Lapic::Xapic(physical_memory_offset + phys_frame.start_address().as_u64())
    } else {
        serial_println!("CPU supports x2APIC! Enabling x2APIC mode...");

        serial_println!("Enabling X2APIC...");
        unsafe {
            ApicBase::write(phys_frame, apic_base_flags | ApicBaseFlags::X2APIC_ENABLE);
            serial_println!(
                "APIC (phys_frame, apic_base_flags): {:#?}",
                ApicBase::read()
            );
        }

        assert!(
            ApicBase::read().1.contains(ApicBaseFlags::X2APIC_ENABLE),
            "x2APIC not enabled"
        );
        serial_println!("X2APIC enabled!");

        Lapic::X2apic
    };

    LAPIC.try_init_once(|| lapic).expect("LAPIC init failed!");

    serial_println!("LAPIC initialized...[ok]");
}
