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
    apic::lapic::registers::DCRT, interrupts::InterruptIndex, serial_println,
    timer::pit::pit_wait_50ms,
};
use crate::{
    apic::lapic::{
        LAPIC,
        registers::{DCRTDivider, ICRT, LVTTR, TimerMode},
    },
    interrupts::eoi,
    print,
};
use x86_64::{instructions::interrupts::without_interrupts, structures::idt::InterruptStackFrame};

/*
************************************************************************************************************************
* Macros
************************************************************************************************************************
*/

macro_rules! lapic {
    () => {
        LAPIC.get().expect("LAPIC not initialized")
    };
}

/*
************************************************************************************************************************
* Types
************************************************************************************************************************
*/

/*
--------------------
* Apic Timer
--------------------
*/

#[repr(u64)]
pub enum ApicTimerMode {
    OneShot = 0b00,
    Periodic = 0b01,
    // TscDeadline = 0b10,
}

impl Into<TimerMode> for ApicTimerMode {
    fn into(self) -> TimerMode {
        match self {
            ApicTimerMode::OneShot => TimerMode::OneShot,
            ApicTimerMode::Periodic => TimerMode::Periodic,
            // ApicTimerMode::TscDeadline => TimerMode::TscDeadline,
        }
    }
}

pub struct ApicTimer {
    calibrated: bool,
    frequency: u64,
}

impl ApicTimer {
    const fn new() -> Self {
        let calibrated = false;
        let frequency: u64 = 0;
        Self {
            calibrated,
            frequency,
        }
    }

    pub fn calibrate(&mut self) {
        serial_println!("Calibrating APIC timer...");
        without_interrupts(|| unsafe {
            let lapic = lapic!();

            lapic.set_dcrt(DCRT::new().with_divide_value(DCRTDivider::DivideBy1)); // divide by 1

            let divider = lapic.get_dcrt();
            assert!(
                divider.divide_value() == DCRTDivider::DivideBy1,
                "Failed to set APIC timer divider"
            );

            let mut sum = 0;
            let samples = 20;
            for _ in 0..samples {
                lapic.set_icrt(ICRT::new().with_initial_count(0xFFFF_FFFF)); // set initial count to max
                pit_wait_50ms();
                sum += lapic.get_ccrt().current_count() as u64; // get current count
            }
            let elapsed_ticks = (0xFFFF_FFFF_u64 * samples - sum) / samples; // elapsed ticks in 50ms
            let frequency = elapsed_ticks * 20;

            self.frequency = frequency;

            serial_println!(
                "Calibrated APIC timer frequency: {} Hz...[ok]",
                self.frequency
            );

            self.calibrated = true;
        });
    }

    pub fn arm(&mut self, mode: ApicTimerMode, ms: u64) {
        assert!(self.calibrated, "APIC timer must be calibrated before use");

        let lapic = lapic!();
        without_interrupts(|| unsafe {
            lapic.set_lvtt(
                LVTTR::new()
                    .with_timer_mode(mode.into())
                    .with_vector(InterruptIndex::ApicTimer as u8),
            ); // set mode and vector number

            lapic.set_icrt(ICRT::new().with_initial_count(((self.frequency * ms) / 1000) as u32)); // set initial count
        });
    }
}

/*
************************************************************************************************************************
* Statics
************************************************************************************************************************
*/
pub static APIC_TIMER: spin::Mutex<ApicTimer> = spin::Mutex::new(ApicTimer::new());

/*
************************************************************************************************************************
* Functions
************************************************************************************************************************
*/
/*
--------------------
* Interrupt Handler
--------------------
*/
pub extern "x86-interrupt" fn apic_timer_handler(_stack_frame: InterruptStackFrame) {
    //   serial_println!("EXCEPTION: APIC TIMER\n{:#?}", stack_frame);
    print!(".");
    eoi(); // rearm
}
