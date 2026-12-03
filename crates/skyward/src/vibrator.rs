//! The phone's own vibrator HAL, played through the binder: the same service
//! the system's framework drives, so a click is the tuned waveform the motor
//! is calibrated for rather than a bare sine the driver made up.
//!
//! haotian runs the stock Xiaomi HAL (`/odm/bin/hw/vendor.xiaomi.hardware.
//! vibratorfeature.service`) as one of the phone's own programs (see the
//! `[[service]]` in `devices/haotian.toml`). The `android.hardware.vibrator.
//! IVibrator/default` instance that process registers is AIDL **version 1**:
//! `int perform(in Effect effect, in IVibratorCallback callback)`. Later
//! versions add an `EffectStrength` argument, so this asks for the v1 shape
//! first and only falls back to the three-argument shape if the service
//! refuses it. While the service is not up (it registers ~20s into the
//! start) the caller falls back to the motor's own force-feedback click.

use anyhow::{bail, Context, Result};
use std::sync::atomic::{AtomicBool, Ordering};
use skyward_binder::driver::{Binder, Handle};
use skyward_binder::parcel::Parcel;
use skyward_binder::service;
use skyward_binder::status;

/// The interface the service serves, and the names it registers under. The
/// plain `default` instance is the standard IVibrator the framework plays
/// clicks through; `vibratorfeature` is Xiaomi's extension of it.
pub const INTERFACE: &str = "android.hardware.vibrator.IVibrator";
pub const NAME: &str = "android.hardware.vibrator.IVibrator/vibratorfeature";
const ALSO: &str = "android.hardware.vibrator.IVibrator/default";

// The interface's methods, numbered in the order it declares them:
// getCapabilities, off, on, perform.
const PERFORM: u32 = 4;
// off() stops whatever is playing and frees the HAL's DynamicEffectThread, so
// the next click is not skipped as "still playing" (TWRP's *_FIX_OFF).
const OFF: u32 = 2;

// The predefined effects the system knows, by the number the interface takes.
const EFFECT_CLICK: i32 = 0;
const EFFECT_TICK: i32 = 2;
// AIDL EffectStrength, used only by the three-argument (v2+) shape.
const STRENGTH_STRONG: i32 = 2;
const STRENGTH_LIGHT: i32 = 0;

/// The phone's own vibrator service, reached over the hardware binder.
pub struct Vibrator {
    binder: Binder,
    said_fail: AtomicBool,
    said_ok: AtomicBool,
}

impl Vibrator {
    /// Open the binder the phone's services register with. Fails only when
    /// there is none; the vibrator service itself may still be starting.
    pub fn open() -> Result<Vibrator> {
        match Binder::open() {
            Ok(binder) => Ok(Vibrator { binder, said_fail: AtomicBool::new(false), said_ok: AtomicBool::new(false) }),
            Err(e) => {
                let _ = skyward_sys::kmsg(&format!("vibrator: open the binder failed: {e:#}"));
                Err(e).context("open the binder")
            }
        }
    }

    /// Append a line to the HAL's own error file so a failure can be read back
    /// off the phone even though the kernel log is noisy.
    fn note(&self, msg: &str) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("/mnt/vendor/persist/vib.err") {
            let _ = writeln!(f, "skyward vibrator: {msg}");
        }
    }

    /// One transact of `perform`, laid out as v1 (2 args) or v2+ (3 args).
    fn call(&self, handle: &Handle<'_>, effect: i32, strength: Option<i32>) -> Result<()> {
        let mut parcel = Parcel::call(INTERFACE);
        parcel.i32(effect);
        if let Some(strength) = strength {
            parcel.i32(strength);
        }
        parcel.no_object(); // null IVibratorCallback, which the HAL accepts
        let reply = handle.transact(PERFORM, &parcel).context("ask the vibrator to perform")?;
        let mut read = reply.read();
        status::ok(&mut read).context("the vibrator refused the effect")?;
        if let Ok(ms) = read.i32() {
            let _ = ms;
        }
        Ok(())
    }

    /// Stop whatever the HAL is playing, so its effect thread is free for the
    /// next click. A failure is ignored: it is only a reset.
    fn stop(&self, handle: &Handle<'_>) {
        let parcel = Parcel::call(INTERFACE);
        if let Ok(reply) = handle.transact(OFF, &parcel) {
            let mut read = reply.read();
            let _ = status::ok(&mut read);
        }
    }

    /// Ask the service to play a predefined effect.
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
            self.stop(&handle);
            match self.call(&handle, effect, None) {
                Ok(()) => return Ok(()),
                Err(two) => match self.call(&handle, effect, Some(strength)) {
                    Ok(()) => Ok(()),
                    Err(three) => Err(anyhow::anyhow!("2-arg ({two:#}); 3-arg ({three:#})")),
                },
            }
        })();
        match &outcome {
            Ok(()) => {
                // 播完一小会儿再 off()，把 HAL 的“正在播放”状态清掉；否则它以为
                // 上一发还没结束，后面侧滑(tick)/连续点就会被 skip effect 跳过 → 消失。
                off_later();
                if !self.said_ok.swap(true, Ordering::Relaxed) {
                    self.note("perform ok (the stock HAL plays the click)");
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

    /// One click of the motor, the system's tuned click.
    pub fn click(&self, strength: i32) -> Result<()> {
        self.perform(EFFECT_CLICK, strength)
    }

    /// One tick, as the system plays it.
    pub fn tick(&self, strength: i32) -> Result<()> {
        self.perform(EFFECT_TICK, strength)
    }
}

/// After the effect has had time to play, ask the HAL to stop, so its
/// `DynamicEffectThread` no longer thinks an effect is still playing (which
/// makes it skip the next click — the reason vibration "disappears" after a
/// swipe-back tick or a run of clicks). A fresh binder in its own thread, so
/// the UI never waits.
fn off_later() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(70));
        let Ok(binder) = Binder::open() else { return };
        for name in [NAME, ALSO] {
            if let Ok(Some(handle)) = service::find(&binder, name) {
                let parcel = Parcel::call(INTERFACE);
                let _ = handle.transact(OFF, &parcel);
                break;
            }
        }
    });
}
