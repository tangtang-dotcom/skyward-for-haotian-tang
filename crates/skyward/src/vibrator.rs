//! The phone's own vibrator HAL, played through the binder: the same service
//! the system's framework drives, so a click is the tuned waveform the motor
//! is calibrated for rather than a bare sine the driver made up.
//!
//! The recovery starts it as one of the phone's own programs (see the
//! `[[service]]` entry in `devices/haotian.toml`). While it is not up — before
//! it has registered, or on a phone whose build has no such service — the
//! caller falls back to the motor's own force-feedback click in `haptics`.

use anyhow::{Context, Result};
use skyward_binder::driver::Binder;
use skyward_binder::parcel::Parcel;
use skyward_binder::service;
use skyward_binder::status;

/// The interface the service serves, and the name it registers under.
pub const INTERFACE: &str = "android.hardware.vibrator.IVibrator";
pub const NAME: &str = "android.hardware.vibrator.IVibrator/vibratorfeature";

// The interface's methods, numbered in the order it declares them.
const PERFORM: u32 = 4;

// The predefined effects the system knows, by the number the interface takes.
const EFFECT_CLICK: i32 = 0;
const EFFECT_TICK: i32 = 2;

/// The phone's own vibrator service, reached over the hardware binder.
pub struct Vibrator {
    binder: Binder,
}

impl Vibrator {
    /// Open the binder the phone's services register with. Fails only when
    /// there is none; the vibrator service itself may still be starting.
    pub fn open() -> Result<Vibrator> {
        Ok(Vibrator { binder: Binder::open().context("open the binder")? })
    }

    /// Ask the service to play a predefined effect, at the strength the
    /// motor's own calibration gives it.
    fn perform(&self, effect: i32) -> Result<()> {
        let handle = service::find(&self.binder, NAME)?.context("the vibrator service is not registered")?;
        let mut parcel = Parcel::call(INTERFACE);
        parcel.i32(effect);
        parcel.no_object(); // a click wants no callback
        let reply = handle.transact(PERFORM, &parcel).context("ask the vibrator to perform")?;
        let mut read = reply.read();
        status::ok(&mut read).context("the vibrator refused the effect")?;
        let _ = read.i32(); // the effect's result
        Ok(())
    }

    /// One click of the motor, the system's tuned click.
    pub fn click(&self) -> Result<()> {
        self.perform(EFFECT_CLICK)
    }

    /// One tick, as the system plays it.
    pub fn tick(&self) -> Result<()> {
        self.perform(EFFECT_TICK)
    }
}
