//! The phone's own vibrator HAL, played through the binder: the same service
//! the system's framework drives, so a click is the tuned waveform the motor
//! is calibrated for rather than a bare sine the driver made up.
//!
//! The recovery starts it as one of the phone's own programs (see the
//! `[[service]]` entry in `devices/haotian.toml`). While it is not up — before
//! it has registered, or on a phone whose build has no such service — the
//! caller falls back to the motor's own force-feedback click in `haptics`.

use anyhow::{Context, Result};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use skyward_binder::driver::Binder;
use skyward_binder::parcel::Parcel;
use skyward_binder::service;
use skyward_binder::status;

/// The interface the service serves, and the name it registers under.
pub const INTERFACE: &str = "android.hardware.vibrator.IVibrator";
pub const NAME: &str = "android.hardware.vibrator.IVibrator/default";
/// Xiaomi registers a second instance under this name; tried if default is absent.
pub const ALSO: &str = "android.hardware.vibrator.IVibrator/vibratorfeature";

// The interface's methods, numbered in the order it declares them:
// getCapabilities, off, on, perform.
const PERFORM: u32 = 4;
// AIDL fixes getInterfaceVersion to the last transaction; its reply has the
// version int, which tells us whether perform takes an EffectStrength.
const GET_INTERFACE_VERSION: u32 = 0x00ff_ffff;

// The predefined effects the system knows, by the number the interface takes.
const EFFECT_CLICK: i32 = 0;
const EFFECT_TICK: i32 = 2;

// The strengths a predefined effect can be asked for.
const STRENGTH_LIGHT: i32 = 0;
const STRENGTH_MEDIUM: i32 = 1;
const STRENGTH_STRONG: i32 = 2;

/// -2 = not read yet, -1 = the service answered something else/older.
const VERSION_UNKNOWN: i32 = -2;

/// Said once when the service is asked for and is not there.
static SAID_MISSING: AtomicBool = AtomicBool::new(false);

/// The phone's own vibrator service, reached over the hardware binder.
pub struct Vibrator {
    binder: Binder,
    version: AtomicI32,
}

impl Vibrator {
    /// Open the binder the phone's services register with. Fails only when
    /// there is none; the vibrator service itself may still be starting.
    pub fn open() -> Result<Vibrator> {
        match Binder::open() {
            Ok(binder) => Ok(Vibrator { binder, version: AtomicI32::new(VERSION_UNKNOWN) }),
            Err(e) => {
                let _ = skyward_sys::kmsg(&format!("vibrator: open the binder failed: {e:#}"));
                Err(e).context("open the binder")
            }
        }
    }

    /// Ask the service to play a predefined effect at the given strength.
    ///
    /// The AIDL `perform` grew an `EffectStrength` argument in v2, so the
    /// number of arguments depends on the version the HAL implements. We ask
    /// the service for its version once and lay the parcel out to match.
    fn perform(&self, effect: i32, strength: i32) -> Result<()> {
        let outcome = (|| -> Result<()> {
            let mut found = None;
            for name in [NAME, ALSO] {
                if let Some(handle) = service::find(&self.binder, name)? {
                    found = Some(handle);
                    break;
                }
            }
            let handle = match found {
                Some(handle) => handle,
                None => anyhow::bail!("the vibrator service ({NAME} or {ALSO}) is not registered"),
            };
            let mut version = self.version.load(Ordering::Relaxed);
            if version == VERSION_UNKNOWN {
                version = -1;
                let ask = Parcel::call(INTERFACE);
                if let Ok(reply) = handle.transact(GET_INTERFACE_VERSION, &ask) {
                    let mut read = reply.read();
                    if status::ok(&mut read).is_ok() {
                        if let Ok(v) = read.i32() {
                            version = v;
                        }
                    }
                }
                self.version.store(version, Ordering::Relaxed);
            }
            let mut parcel = Parcel::call(INTERFACE);
            parcel.i32(effect);
            if version >= 2 || version < 0 {
                parcel.i32(strength); // v2+: perform(Effect, EffectStrength, callback)
            }
            parcel.no_object(); // a click wants no callback
            let reply = handle.transact(PERFORM, &parcel).context("ask the vibrator to perform")?;
            let mut read = reply.read();
            status::ok(&mut read).context("the vibrator refused the effect")?;
            let _ = read.i32(); // the effect's result
            Ok(())
        })();
        if let Err(e) = &outcome
            && !SAID_MISSING.swap(true, Ordering::Relaxed)
        {
            let _ = skyward_sys::kmsg(&format!("vibrator: HAL call failed, the motor's own click plays instead: {e:#}"));
        }
        outcome
    }

    /// One click of the motor, the system's tuned click.
    pub fn click(&self) -> Result<()> {
        self.perform(EFFECT_CLICK, STRENGTH_STRONG)
    }

    /// One tick, as the system plays it.
    pub fn tick(&self) -> Result<()> {
        self.perform(EFFECT_TICK, STRENGTH_LIGHT)
    }
}
