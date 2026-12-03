//! The phone's own vibrator HAL, driven over the binder: the same service the
//! system's framework plays through, so a click is the tuned waveform the
//! motor is calibrated for.
//!
//! The crucial part YARP gets from the C++ framework and a bare client does
//! not: every `perform` is handed an `IVibratorCallback` we serve. The HAL
//! tells that callback when the effect has finished, and only then resets its
//! `DynamicEffectThread`. Without it the thread believes an effect is still
//! playing and skips the next click (vibration "disappears" after a swipe-back
//! tick or a run of clicks). So this opens a serving binder, keeps a callback
//! object on it, spawns threads to answer the HAL's `onComplete`, and passes
//! that object's handle with every effect.

use anyhow::{bail, Context, Result};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;
use skyward_binder::driver::{Binder, Handle};
use skyward_binder::parcel::{Parcel, Reader};
use skyward_binder::serve::{Object, Objects};
use skyward_binder::service;
use skyward_binder::status::{self, Refusal};

/// The interface the service serves, and the names it registers under.
pub const INTERFACE: &str = "android.hardware.vibrator.IVibrator";
pub const NAME: &str = "android.hardware.vibrator.IVibrator/vibratorfeature";
const ALSO: &str = "android.hardware.vibrator.IVibrator/default";

/// The callback interface the HAL calls when an effect has finished.
const CALLBACK: &str = "android.hardware.vibrator.IVibratorCallback";

/// The hash the callback interface is frozen at, as the HAL's own copy of it
/// says: a callback that reports another hash is not the interface the HAL
/// knows, and it will not call it.
const CALLBACK_HASH: &str = "c89ccddc3b6396de786662badc42594f02ee4957";

// The interface's methods, numbered in the order it declares them:
// getCapabilities, off, on, perform.
const PERFORM: u32 = 4;
/// `off()`, which stops what is playing and frees the HAL's effect thread.
const OFF: u32 = 2;
// AIDL getInterfaceVersion, fixed at the top of the method range.
const INTERFACE_VERSION: u32 = 0x00ff_ffff;

// The predefined effects the system knows, by the number the interface takes.
const EFFECT_CLICK: i32 = 0;
const EFFECT_TICK: i32 = 2;

/// `onComplete` is the callback's first (and only) method.
const ON_COMPLETE: u32 = 1;

/// How long an effect is given to play before it is stopped: longer than the
/// heaviest click the HAL plays, so the stop only ever clears the state.
const AFTER_PLAY: std::time::Duration = std::time::Duration::from_millis(80);

/// The phone's own vibrator service, reached over the binder, with the
/// callback the HAL reports completions to.
pub struct Vibrator {
    binder: Arc<Binder>,
    /// The number our callback object is served under on `binder`, written
    /// into every `perform`.
    callback: u64,
    /// The interface version the service reports, learnt once.
    version: AtomicI32,
    said_ok: AtomicBool,
    said_fail: AtomicBool,
}

/// The `IVibratorCallback` we serve: the HAL calls `onComplete(int)` when the
/// effect it was given has finished, and that is what lets it reset.
struct OnComplete;

impl Object<Binder> for OnComplete {
    fn interface(&self) -> &'static str {
        CALLBACK
    }

    fn version(&self) -> i32 {
        1
    }

    fn hash(&self) -> &'static str {
        CALLBACK_HASH
    }

    fn call(&self, _with: &Binder, code: u32, read: &mut Reader) -> Result<Option<Parcel>, Refusal> {
        if code == ON_COMPLETE {
            // (int timestamp); it is oneway, so nothing rides back.
            let _ = read.i32();
            return Ok(Some(status::went_through()));
        }
        Ok(None)
    }
}

impl Vibrator {
    /// Open the binder we serve the callback through and keep the callback
    /// object on it. Fails only when the driver cannot be opened; the vibrator
    /// service itself may still be starting.
    pub fn open() -> Result<Vibrator> {
        let objects: Arc<Objects<Binder>> = Arc::new(Objects::default());
        let binder = Arc::new(Binder::serving(objects.clone()).context("open the driver to play the vibrator through")?);
        for thread in 0..2 {
            let taking = binder.clone();
            std::thread::Builder::new()
                .name(format!("vibrator-callback-{thread}"))
                .spawn(move || {
                    let Err(e) = taking.serve();
                    let _ = skyward_sys::kmsg(&format!("vibrator: a callback thread stopped: {e:#}"));
                })
                .context("start a thread to take the vibrator's callbacks")?;
        }
        let callback = objects.keep(Arc::new(OnComplete));
        Ok(Vibrator {
            binder,
            callback,
            version: AtomicI32::new(-2),
            said_ok: AtomicBool::new(false),
            said_fail: AtomicBool::new(false),
        })
    }

    fn note(&self, message: &str) {
        let _ = skyward_sys::kmsg(&format!("vibrator: {message}"));
    }

    fn interface_version(&self, handle: &Handle<'_>) -> i32 {
        if let Ok(reply) = handle.transact(INTERFACE_VERSION, &Parcel::call(INTERFACE)) {
            let mut read = reply.read();
            if let Ok(v) = read.i32() {
                return v;
            }
        }
        -1
    }

    /// `off()`: stop whatever the HAL is playing. Its `DynamicEffectThread`
    /// is freed by it, so the click that follows is not skipped as "still
    /// playing" (TWRP's `*_FIX_OFF` does the same). A failure is ignored: it
    /// is only a reset.
    fn stop(&self, handle: &Handle<'_>) {
        if let Ok(reply) = handle.transact(OFF, &Parcel::call(INTERFACE)) {
            let mut read = reply.read();
            let _ = status::ok(&mut read);
        }
    }

    /// Stop once the effect has had time to play: on the binder this vibrator
    /// already serves through, in a thread of its own, so the page never
    /// waits for it and no second binder competes with the first.
    fn stop_after(&self) {
        let binder = self.binder.clone();
        let _ = std::thread::Builder::new().name("vibrator-off".into()).spawn(move || {
            std::thread::sleep(AFTER_PLAY);
            for name in [NAME, ALSO] {
                if let Ok(Some(handle)) = service::find(&binder, name) {
                    if let Ok(reply) = handle.transact(OFF, &Parcel::call(INTERFACE)) {
                        let mut read = reply.read();
                        let _ = status::ok(&mut read);
                    }
                    break;
                }
            }
        });
    }

    /// One `perform`, with the callback attached. `three` picks the newer
    /// `(Effect, EffectStrength, callback)` shape over the v1 `(Effect,
    /// callback)` one.
    fn call(&self, handle: &Handle<'_>, effect: i32, strength: i32, three: bool) -> Result<()> {
        let mut parcel = Parcel::call(INTERFACE);
        parcel.i32(effect);
        if three {
            parcel.i32(strength);
        }
        parcel.object(self.callback);
        let reply = handle.transact(PERFORM, &parcel).context("ask the vibrator to perform")?;
        let mut read = reply.read();
        status::ok(&mut read).context("the vibrator refused the effect")?;
        let _ = read.i32();
        Ok(())
    }

    /// Ask the service to play a predefined effect, with the completion
    /// callback the HAL needs to reset itself.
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
                None => bail!("the vibrator service ({NAME} / {ALSO}) is not registered yet"),
            };
            let mut version = self.version.load(Ordering::Relaxed);
            if version == -2 {
                version = self.interface_version(&handle);
                self.version.store(version, Ordering::Relaxed);
            }
            // The HAL's DynamicEffectThread plays one effect at a time and is
            // freed only when the effect it holds has completed. Stopping
            // first is what TWRP's `TW_SUPPORT_INPUT_AIDL_HAPTICS_FIX_OFF`
            // does: it makes the HAL end whatever it believes is playing,
            // calling the callback it was given, so the click that follows is
            // played rather than skipped.
            self.stop(&handle);
            // v2+ takes the strength; a v1 service (this phone) takes only the
            // effect and the callback. When the version is unknown, try v1
            // first and fall back to the three-argument shape.
            let played = match version {
                v if v >= 2 => self.call(&handle, effect, strength, true),
                1 => self.call(&handle, effect, strength, false),
                _ => match self.call(&handle, effect, strength, false) {
                    Ok(()) => Ok(()),
                    Err(two) => self
                        .call(&handle, effect, strength, true)
                        .map_err(|three| anyhow::anyhow!("2-arg ({two:#}); 3-arg ({three:#})")),
                },
            };
            // And once more after it has played, so the thread is free even if
            // the HAL never called the callback (the callback is oneway, and a
            // HAL that has gone leaves it unanswered).
            if played.is_ok() {
                self.stop_after();
            }
            played
        })();
        match &outcome {
            Ok(()) => {
                if !self.said_ok.swap(true, Ordering::Relaxed) {
                    self.note("perform ok, with the completion callback (the stock HAL plays the click)");
                }
            }
            Err(e) => {
                if !self.said_fail.swap(true, Ordering::Relaxed) {
                    self.note(&format!("perform failed: {e:#}"));
                }
            }
        }
        outcome
    }

    /// One click of the motor, the system's tuned click, at the strength the
    /// slider's position gives (0 light, 1 medium, 2 strong).
    pub fn click(&self, strength: i32) -> Result<()> {
        self.perform(EFFECT_CLICK, strength)
    }

    /// One tick, as the system plays it.
    pub fn tick(&self, strength: i32) -> Result<()> {
        self.perform(EFFECT_TICK, strength)
    }
}
