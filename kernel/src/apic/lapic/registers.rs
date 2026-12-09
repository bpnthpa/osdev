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

use modular_bitfield::Specifier;
use modular_bitfield::bitfield;
use modular_bitfield::specifiers::*;
use x86_64::registers::model_specific::Msr;

/*
************************************************************************************************************************
* Macros
************************************************************************************************************************
*/

macro_rules! impl_primitive_conv {
    ($name:ident, $t:ty) => {
        impl From<$t> for $name {
            fn from(value: $t) -> $name {
                $name::from_bytes(value.to_le_bytes())
            }
        }

        impl From<$name> for $t {
            fn from(value: $name) -> $t {
                <$t>::from_le_bytes(value.into_bytes())
            }
        }
    };
}

/*
************************************************************************************************************************
* Types
************************************************************************************************************************
*/

/*
------------------------
* Offsets
------------------------
*/
#[allow(unused)]
#[repr(u32)]
#[derive(Debug, Clone, Copy)]
#[rustfmt::skip]
pub enum RegisterOffset {
    EOIR  = 0x0B0, // End of Interrupt
    SIVR  = 0x0F0, // Spurious Interrupt Vector Register
    LVTTR = 0x320, // Local Vector Table (LVT) Timer Register
    ICRT   = 0x380, // Initial Count Register for Timer
    CCRT   = 0x390, // Current Count Register for Timer
    DCRT   = 0x3E0, // Divide Configuration Register for Timer
}

impl RegisterOffset {
    pub const fn as_xapic_offset(&self) -> u32 {
        *self as u32
    }

    pub const fn as_x2apic_msr(&self) -> Msr {
        Msr::new(0x800 | (*self as u32) >> 4)
    }
}

/*
------------------------
* LVT Entry
------------------------
*/

#[derive(Specifier)]
#[bits = 3]
pub enum DeliveryMode {
    Fixed = 0b000,
    SMI = 0b010,  // vector must be 0x00
    NMI = 0b100,  // vector ignored
    INIT = 0b101, // vector must be 0x00 (not for LVT CMCI, thermal, perf)
    ExtINT = 0b111,
}

#[derive(Specifier)]
#[bits = 1]
pub enum DestinationMode {
    Physical = 0b0,
    Logical = 0b1,
}

#[derive(Specifier)]
#[bits = 1]
pub enum DeliveryStatus {
    Idle = 0b0,
    Pending = 0b1,
}

#[derive(Specifier)]
#[bits = 1]
pub enum PinPolarity {
    ActiveHigh = 0b0,
    ActiveLow = 0b1,
}

#[derive(Specifier)]
#[bits = 1]
pub enum TriggerMode {
    EdgeSensitive = 0b0,
    LevelSensitive = 0b1,
}

#[bitfield(bits = 32)]
pub struct LVTEntry {
    #[bits = 8]
    pub vector: B8,
    #[bits = 3]
    pub delivery_mode: DeliveryMode,
    #[bits = 1]
    pub destination_mode: DestinationMode,
    #[bits = 1]
    #[skip(setters)]
    pub delivery_status: DeliveryStatus,
    #[bits = 1]
    pub pin_polarity: PinPolarity,
    #[bits = 1]
    #[skip(setters)]
    pub remote_irr: bool,
    #[bits = 1]
    pub trigger_mode: TriggerMode,
    #[bits = 1]
    pub mask: bool,
    #[skip]
    __: B15,
}

/*
------------------------
* SIVR
------------------------
*/

#[bitfield(bits = 32)]
pub struct SIVR {
    #[bits = 8]
    pub vector: B8,
    #[bits = 1]
    pub apic_enable: bool,
    #[bits = 1]
    #[skip]
    focus_processor_checking: bool,
    #[skip]
    __: B22,
}

impl_primitive_conv!(SIVR, u32);

/*
------------------------
* LVTTR
------------------------
*/

#[derive(Specifier)]
#[bits = 2]
pub enum TimerMode {
    OneShot = 0b00,
    Periodic = 0b01,
    TscDeadline = 0b10,
}

#[bitfield(bits = 32)]
pub struct LVTTR {
    #[bits = 8]
    pub vector: B8,
    #[skip]
    #[bits = 4]
    __: B4,
    #[bits = 1]
    #[skip(setters)]
    pub delivery_status: DeliveryStatus,
    #[skip]
    #[bits = 3]
    __: B3,
    #[bits = 1]
    pub mask: bool,
    #[bits = 2]
    pub timer_mode: TimerMode,
    #[skip]
    __: B13,
}

impl_primitive_conv!(LVTTR, u32);

/*
------------------------
* ICRT
------------------------
*/

#[bitfield(bits = 32)]
pub struct ICRT {
    #[bits = 32]
    pub initial_count: B32,
}

impl_primitive_conv!(ICRT, u32);

/*
------------------------
* CCRT
------------------------
*/
#[bitfield(bits = 32)]
pub struct CCRT {
    #[bits = 32]
    #[skip(setters)]
    pub current_count: B32,
}

impl_primitive_conv!(CCRT, u32);
/*
------------------------
* DCRT
------------------------
*/

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
#[derive(Specifier)]
#[bits = 4]
#[rustfmt::skip]
pub enum DCRTDivider {
    DivideBy1   = 0b1011,
    DivideBy2   = 0b0000,
    DivideBy4   = 0b0001,
    DivideBy8   = 0b0010,
    DivideBy16  = 0b0011,
    DivideBy32  = 0b1000,
    DivideBy64  = 0b1001,
    DivideBy128 = 0b1010,
}

impl DCRTDivider {
    pub const fn as_divisor(&self) -> u8 {
        match self {
            DCRTDivider::DivideBy1 => 1,
            DCRTDivider::DivideBy2 => 2,
            DCRTDivider::DivideBy4 => 4,
            DCRTDivider::DivideBy8 => 8,
            DCRTDivider::DivideBy16 => 16,
            DCRTDivider::DivideBy32 => 32,
            DCRTDivider::DivideBy64 => 64,
            DCRTDivider::DivideBy128 => 128,
        }
    }
}

impl From<u8> for DCRTDivider {
    fn from(value: u8) -> Self {
        match value {
            1 => DCRTDivider::DivideBy1,
            2 => DCRTDivider::DivideBy2,
            4 => DCRTDivider::DivideBy4,
            8 => DCRTDivider::DivideBy8,
            16 => DCRTDivider::DivideBy16,
            32 => DCRTDivider::DivideBy32,
            64 => DCRTDivider::DivideBy64,
            128 => DCRTDivider::DivideBy128,
            _ => panic!("Invalid DCRT divider value: {:#b}", value),
        }
    }
}

#[bitfield(bits = 32)]
pub struct DCRT {
    #[bits = 4]
    pub divide_value: DCRTDivider,
    #[skip]
    __: B28,
}

impl_primitive_conv!(DCRT, u32);
