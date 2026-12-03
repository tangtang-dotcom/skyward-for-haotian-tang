//! The motor, played through the kernel's force-feedback interface.
//!
//! A click is a short sine at the motor's own resonant frequency, with a
//! one-millisecond rise and a fade over the tail: the rise makes it a tap
//! rather than a thump, and the fade keeps it from rumbling. The slider
//! moves both how far the motor throws (the magnitude) and how long it
//! swings (its length), which is what a finger reads as "how strong".
//!
//! This motor is a Cirrus Logic CS40L26. Its firmware keeps the tuned
//! waveforms the installed system plays, but in a recovery those cannot be
//! loaded (`Invalid OWT index: -1`, `Failed to get user data`), so a click
//! here is one the driver makes up as a sine. That is the whole of what this
//! module does: it is deliberately one path, no kept-waveform or sample
//! uploads, no fallbacks.

use anyhow::{anyhow, ensure, Context, Result};
use evdev::raw_stream::RawDevice;
use skyward_config::Strength;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

// linux/input-event-codes.h
const EV_FF: u16 = 0x15;
const FF_PERIODIC: u16 = 0x51;
const FF_SINE: u16 = 0x5a;
const FF_SQUARE: u16 = 0x53;

/// What these motors swing at when the driver says the frequency nowhere.
const NOMINAL_HZ: f32 = 172.4;

/// How long a click runs at the lightest and at the heaviest. At a couple of
/// hundred hertz that is a handful of swings: a click, not a buzz.
const LIGHT_CLICK_MS: u16 = 8;
const HEAVY_CLICK_MS: u16 = 30;

/// How long the swing takes to come up. A swing that starts at full strength
/// cracks; one that comes up over a millisecond is the tick of a motor.
const ATTACK_MS: u16 = 1;

/// How long a click of `length` takes to fade out: two fifths of it.
fn fade_of(length: u16) -> u16 {
    u16::max(2, length / 2)
}

/// How long a click at `share` of the full strength is: the slider's position
/// read as a length, from the light click to the heavy one.
fn length_of(share: f32) -> Duration {
    let share = f64::from(share.clamp(0.0, 1.0));
    let light = f64::from(LIGHT_CLICK_MS);
    let heavy = f64::from(HEAVY_CLICK_MS);
    Duration::from_millis((light + (heavy - light) * share).round() as u64)
}

/// The share of the click's full strength at the slider's `position`.
fn share(strength: &Strength, position: f32) -> f32 {
    let at = position.clamp(0.0, 1.0);
    let lightest = strength.lightest.max(1e-4);
    // 指数(等比)映射：低档明显更弱、高档到满，滑块的变化比线性更可感。
    lightest * (strength.strongest / lightest).powf(at)
}

/// How strongly the two ticks of the screen going off are played, whatever
/// the slider says, and how much lighter the second is than the first.
const TICKS_STRENGTH: f32 = 0.415;
const TICK_SECOND: f32 = 0.79;
const TICK_GAP: Duration = Duration::from_millis(55);

/// The vibration motor. A click is loaded, played and taken away as it runs.
pub struct Haptics {
    dev: File,
    hz: f32,
    strength: Strength,
}

impl Haptics {
    /// Open the force-feedback device and read the motor's frequency.
    pub fn open(cfg: &skyward_config::Haptics) -> Result<Haptics> {
        let (path, dev) = motor()?;
        let hz = match &cfg.resonance {
            Some(file) => resonance(file).unwrap_or_else(|e| {
                let _ = skyward_sys::kmsg(&format!(
                    "the motor's resonant frequency is not read, so {NOMINAL_HZ} Hz is used: {e:#}"
                ));
                NOMINAL_HZ
            }),
            None => NOMINAL_HZ,
        };
        eprintln!("haptics {}: a click is a sine at {hz} Hz", path.display());
        Ok(Haptics { dev, hz, strength: cfg.strength })
    }

    /// One click at the strength the slider's `position` gives. Returns how
    /// long it played.
    pub fn click(&mut self, position: f32) -> Result<Duration> {
        // 这颗 cs40l26 的 FF 不理会 periodic.magnitude，只按 replay 时长驱动，
        // 所以滑块必须落到「时长」上才能真正改变力度：低=8ms(轻) 高=30ms(重)。
        let length = length_of(position);
        let sh = share(&self.strength, position);
        self.play_sine(length, sh)?;
        Ok(length)
    }

    /// The two ticks of the screen going off, as the system plays them: the
    /// second lighter, a short gap between.
    pub fn ticks(&mut self) -> Result<Duration> {
        let first = length_of(TICKS_STRENGTH);
        self.play_sine(first, TICKS_STRENGTH)?;
        std::thread::sleep(TICK_GAP);
        let second = length_of(TICKS_STRENGTH * TICK_SECOND);
        self.play_sine(second, TICKS_STRENGTH * TICK_SECOND)?;
        Ok(first + TICK_GAP + second)
    }

    /// Load, play and take away one sine of `length` at `share` of full
    /// strength.
    fn play_sine(&mut self, length: Duration, share: f32) -> Result<()> {
        // 方波驱动力更猛、更有“力度”；驱动不支持时退回正弦。
        match self.play_wave(length, share, FF_SQUARE) {
            Ok(()) => Ok(()),
            Err(_) => self.play_wave(length, share, FF_SINE),
        }
    }

    fn play_wave(&mut self, length: Duration, share: f32, waveform: u16) -> Result<()> {
        let millis = length.as_millis() as u16;
        let periodic = libc::ff_periodic_effect {
            waveform,
            period: period_of(self.hz),
            magnitude: (share.clamp(0.0, 1.0) * f32::from(i16::MAX)).round() as i16,
            offset: 0,
            phase: 0,
            envelope: libc::ff_envelope {
                attack_length: ATTACK_MS,
                attack_level: 0,
                fade_length: fade_of(millis),
                fade_level: 0,
            },
            custom_len: 0,
            custom_data: std::ptr::null_mut(),
        };
        let mut effect = libc::ff_effect {
            type_: FF_PERIODIC,
            id: -1,
            direction: 0,
            trigger: libc::ff_trigger { button: 0, interval: 0 },
            replay: libc::ff_replay { length: millis, delay: 0 },
            u: [0; 4],
        };
        // The union holds the periodic effect; it is exactly as large.
        const _: () = assert!(std::mem::size_of::<libc::ff_periodic_effect>() == std::mem::size_of::<[u64; 4]>());
        effect.u = unsafe { std::mem::transmute::<libc::ff_periodic_effect, [u64; 4]>(periodic) };
        // EVIOCSFF: _IOW('E', 0x80, struct ff_effect)
        let size = std::mem::size_of::<libc::ff_effect>() as u32;
        let request = (1u32 << 30) | (size << 16) | (u32::from(b'E') << 8) | 0x80;
        if unsafe { libc::ioctl(self.dev.as_raw_fd(), request as _, &mut effect) } < 0 {
            return Err(io::Error::last_os_error()).context("load the click");
        }
        play(&mut self.dev, effect.id).context("play the click")?;
        std::thread::sleep(length);
        erase(&self.dev, effect.id).context("take the click away")?;
        Ok(())
    }
}

/// Play the configured click once at `position`, or the ticks of the screen
/// going off, saying how strongly and for how long, for trying a motor.
pub fn probe(cfg: &skyward_config::Haptics, position: f32, ticks: bool) -> Result<()> {
    // With the HAL owning the motor, the force-feedback device is not ours to
    // open: report what a click would be, and let the HAL play it.
    if hal_owns(cfg) {
        let length = if ticks { length_of(TICKS_STRENGTH) } else { length_of(position) };
        let strength = if ticks { TICKS_STRENGTH } else { share(&cfg.strength, position) };
        let what = if ticks { "ticks" } else { "click" };
        println!("the phone's own vibrator HAL plays the {what} at {strength:.3} of the full strength, {} ms long", length.as_millis());
        return Ok(());
    }
    let mut haptics = Haptics::open(cfg)?;
    let (what, strength, length) = if ticks {
        ("ticks", TICKS_STRENGTH, haptics.ticks()?)
    } else {
        ("click", share(&cfg.strength, position), haptics.click(position)?)
    };
    std::thread::sleep(length);
    println!("played the {what} at {strength:.3} of the full strength, {} ms long", length.as_millis());
    Ok(())
}

/// Bring the motor's driver up: place the firmware it asks the kernel's
/// loader for, load the modules it is in, and probe the motor again if the
/// driver spent its probe on the empty folder the recovery leaves.
pub fn bring_up(cfg: &skyward_config::Haptics, sources: &[String]) -> Result<()> {
    for file in &cfg.firmware {
        crate::wlan::place_firmware(file)?;
    }
    if !cfg.modules.is_empty() {
        let dirs = sources.iter().map(|s| skyward_modules::source_dir(s)).collect::<Result<Vec<_>>>()?;
        for path in skyward_modules::load(&dirs, &cfg.modules)? {
            skyward_sys::kmsg(&format!("loaded {} for the motor", path.display()))?;
        }
    }
    if !cfg.firmware.is_empty() && !any_motor() {
        reprobe(cfg)?;
    }
    if cfg.modules.iter().any(|m| m.contains("cs40l26")) {
        bring_up_vibrator_hal();
        // The ROM wavetable is only re-initialised when the HAL is not going
        // to own the motor: the HAL plays the tuned waveforms out of that
        // table, and writing it under the HAL leaves every effect it loads
        // with no user data (`Failed to get user data` in the kernel log).
        if cfg.service.is_none() {
            for n in 0..=10 {
                let p = format!("/sys/bus/i2c/drivers/cs40l26/0-0043/input/input{n}/default/init_rom_wavetable");
                if std::path::Path::new(&p).exists() {
                    if let Err(e) = std::fs::write(&p, b"1") {
                        let _ = skyward_sys::kmsg(&format!("the motor's ROM waveforms are not initialised at {p}: {e:#}"));
                    }
                }
            }
        }
    }
    if let Some(path) = &cfg.service {
        keep_hal(path);
    }
    Ok(())
}

/// Whether the phone's own vibrator HAL is the one that plays the motor: it
/// owns the force-feedback device while it runs, so nothing else may load
/// effects on it, and a click is the HAL's tuned waveform rather than a
/// sine the driver makes up.
pub fn hal_owns(cfg: &skyward_config::Haptics) -> bool {
    cfg.service.is_some()
}

/// How long the vibrator HAL is given between being started and being looked
/// for again.
const HAL_AGAIN: Duration = Duration::from_millis(20);

/// Where the HAL finds the libraries it loads, as init's service line has
/// them searched on this phone.
const HAL_LIBRARIES: &str = "/odm/lib64:/vendor/lib64:/system/lib64";

/// Whether the phone's own vibrator HAL has been asked to keep running and
/// could not: it was started, ended at once, and kept ending, so the recovery
/// stopped starting it again and plays the motor itself.
static HAL_GAVE_UP: AtomicBool = AtomicBool::new(false);

/// Whether the motor is the recovery's to play because the phone's own HAL
/// could not be kept running.
pub fn hal_gave_up() -> bool {
    HAL_GAVE_UP.load(Ordering::Relaxed)
}

/// Where the HAL's own words are kept: it writes why it would not start to
/// its error stream, and that stream is what says what is missing.
const HAL_WORDS: &str = "/tmp/vibrator-hal";

/// How many times the HAL may end at once before another way of starting it
/// is tried, and how soon an end counts as at once.
const HAL_TRIES: u32 = 3;
const HAL_ALIVE: Duration = Duration::from_secs(2);

/// The ways of starting the HAL, in the order they are tried. init sets no
/// library folder at all and lets the linker's own configuration pick the
/// namespace the program's path belongs to; a `LD_LIBRARY_PATH` overrides
/// that and makes every library come from one flat search, which on this
/// phone loses the APEX folders (`libxml2` wants `libandroidicu`, which only
/// lives under `/apex/com.android.i18n`). So init's way comes first, and the
/// flat search is the fallback for a recovery whose linker configuration
/// knows nothing of `/odm`.
const HAL_WAYS: [Option<&str>; 2] = [None, Some(HAL_LIBRARIES)];

/// Keep the phone's own vibrator HAL running for as long as the recovery
/// runs: it is started as the recovery's other programs are, but without
/// waiting for it, and one that has ended is started again at once rather
/// than after the second a supervised program waits. The HAL holds the
/// motor's playing state, so a gap with no HAL is a click skipped.
///
/// A HAL that cannot start at all — a library the recovery's own system does
/// not carry, say — is tried each way above, and its error stream is put in
/// the kernel's log; after that the recovery leaves the motor to the
/// force-feedback device rather than spending the run restarting it.
fn keep_hal(path: &str) {
    let path = path.to_string();
    let _ = std::thread::Builder::new().name("vibrator-hal".into()).spawn(move || {
        for (way, libraries) in HAL_WAYS.into_iter().enumerate() {
            let mut ended_at_once = 0;
            loop {
                let words = format!("{HAL_WORDS}-{way}.err");
                let err = std::fs::OpenOptions::new().create(true).write(true).truncate(true).open(&words).ok();
                let mut command = std::process::Command::new(&path);
                command
                    .current_dir("/")
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(err.map_or_else(std::process::Stdio::null, std::process::Stdio::from))
                    // What init's service line sets for it.
                    .env("RICHTAP_DEVICE_PATH", "/dev/qcom_haptic")
                    .env("ENV_RICHTAP_CONFIG_PATH", "/odm/etc/aac_richtap.config");
                if let Some(libraries) = libraries {
                    command.env("LD_LIBRARY_PATH", libraries);
                }
                let started_at = Instant::now();
                match command.spawn() {
                    Ok(mut child) => {
                        let _ = skyward_sys::kmsg(&format!("vibrator HAL {path} started, pid {} (way {way})", child.id()));
                        let ended = child.wait();
                        let lived = started_at.elapsed();
                        if lived < HAL_ALIVE {
                            ended_at_once += 1;
                            if ended_at_once >= HAL_TRIES {
                                let _ = skyward_sys::kmsg(&format!(
                                    "vibrator HAL {path} ends at once every time (way {way}, {ended:?}); trying it another way"
                                ));
                                if let Ok(its) = std::fs::read_to_string(&words) {
                                    for line in its.lines().take(20) {
                                        let _ = skyward_sys::kmsg(&format!("vibrator HAL (way {way}): {line}"));
                                    }
                                }
                                break;
                            }
                        } else {
                            ended_at_once = 0;
                        }
                        let _ = skyward_sys::kmsg(&format!("vibrator HAL {path} ended after {lived:?}: {ended:?}, starting it again"));
                    }
                    Err(e) => {
                        let _ = skyward_sys::kmsg(&format!("vibrator HAL {path} is not started (way {way}): {e:#}"));
                        ended_at_once += 1;
                        if ended_at_once >= HAL_TRIES {
                            break;
                        }
                    }
                }
                std::thread::sleep(HAL_AGAIN);
            }
        }
        let _ = skyward_sys::kmsg(&format!("vibrator HAL {path} cannot be kept running; the recovery plays the motor itself"));
        HAL_GAVE_UP.store(true, Ordering::Relaxed);
    });
}

/// TWRP/YARP 做法：设原厂 vibratorfeature HAL 属性、把 cs40l26 校准节点交给 system。
fn bring_up_vibrator_hal() {
    use std::os::unix::fs::PermissionsExt;
    for file in ["/odm/etc/build.prop", "/vendor/etc/build.prop"] {
        if let Ok(text) = std::fs::read_to_string(file) {
            for line in text.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') { continue; }
                let Some((k, v)) = line.split_once('=') else { continue };
                let k = k.trim();
                if k.starts_with("sys.haptic.")
                    || k.starts_with("ro.odm.mm.vibrator.")
                    || k.starts_with("ro.vendor.audio.A2H.")
                    || k == "persist.vendor.audio.vibrator.miui_sys_path"
                {
                    let _ = skyward_sys::set_prop(k, v.trim());
                }
            }
        }
    }
    let _ = skyward_sys::set_prop("vendor.haptic.calibrate.done", "1");
    // The properties the HAL reads that no build.prop on this phone carries:
    // the ones the installed system's init has set by the time it starts it.
    // `resonant_frequency` is the motor's own 130 Hz, the same number
    // `f0_stored` gives read as Q14.
    for (name, value) in [
        ("ro.odm.mm.vibrator.sys_path", "/sys/bus/i2c/drivers/cs40l26/0-0043"),
        ("ro.odm.mm.vibrator.device_type", "agm"),
        ("ro.odm.mm.vibrator.cirrus", "true"),
        ("ro.odm.mm.vibrator.lowPowerMode", "true"),
        ("ro.odm.mm.vibrator.resonant_frequency", "130"),
        ("ro.odm.mm.vibrator.slide_effect_protect_time", "20"),
        ("ro.odm.mm.vibrator.audio_haptic_support", "true"),
        ("persist.vendor.audio.vibrator.miui_sys_path", "/sys/bus/i2c/drivers/cs40l26/0-0043"),
        // The strengths the installed system's init sets once it has booted.
        ("vendor.aihaptic.interaction.transient_intensity", "100"),
        ("vendor.aihaptic.interaction.transient_sharpness", "56"),
        ("vendor.aihaptic.interaction.continuous_intensity", "100"),
        ("vendor.aihaptic.interaction.continuous_sharpness", "56"),
        ("vendor.aihaptic.warn.transient_intensity", "100"),
        ("vendor.aihaptic.warn.transient_sharpness", "56"),
        ("vendor.aihaptic.warn.continuous_intensity", "65"),
        ("vendor.aihaptic.warn.continuous_sharpness", "56"),
    ] {
        let _ = skyward_sys::set_prop(name, value);
    }
    let _ = std::fs::create_dir_all("/mnt/vendor/persist/haptics");
    for n in 0..=10 {
        for f in ["redc_stored", "f0_stored", "q_stored"] {
            let p = format!("/sys/bus/i2c/drivers/cs40l26/0-0043/input/input{n}/calibration/{f}");
            if let Ok(md) = std::fs::metadata(&p) {
                let _ = std::os::unix::fs::chown(&p, Some(1000), Some(1000));
                let mut perm = md.permissions();
                perm.set_mode(0o666);
                let _ = std::fs::set_permissions(&p, perm);
            }
        }
    }
}

/// Unbind each configured driver from its device and bind it back, so the
/// driver probes the motor again now its firmware is where the loader looks.
fn reprobe(cfg: &skyward_config::Haptics) -> Result<()> {
    for module in &cfg.modules {
        let driver = driver_name(module);
        let at = Path::new("/sys/bus/i2c/drivers").join(&driver);
        let Ok(listing) = fs::read_dir(&at) else { continue };
        let bound: Vec<_> = listing.flatten().map(|e| e.file_name()).filter(|n| n.to_string_lossy().contains('-')).collect();
        for name in &bound {
            let name = name.to_string_lossy();
            let _ = fs::write(at.join("unbind"), name.as_ref());
            let _ = fs::write(at.join("bind"), name.as_ref());
            skyward_sys::kmsg(&format!("bound {driver} to {name} again so it probes the motor with its firmware"))?;
        }
    }
    let until = std::time::Instant::now() + PROBE_WAIT;
    while std::time::Instant::now() < until {
        if any_motor() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

/// The kernel's name for the driver a module is in: `cs40l26-i2c` is the
/// driver `cs40l26`, and `cs40l26-core` is none.
fn driver_name(module: &str) -> String {
    module.trim_end_matches("-core").trim_end_matches("-i2c").replace('_', "-")
}

/// Whether any input device takes periodic force-feedback effects yet.
fn any_motor() -> bool {
    evdev::raw_stream::enumerate().any(|(_, dev)| takes_periodic(&dev))
}

/// How long a driver may take to make its force-feedback device once bound.
const PROBE_WAIT: Duration = Duration::from_secs(3);

/// The first input device under /dev/input that takes periodic force-feedback
/// effects, opened for writing.
fn motor() -> Result<(PathBuf, File)> {
    for (path, dev) in evdev::raw_stream::enumerate() {
        if takes_periodic(&dev) {
            let file = OpenOptions::new().read(true).write(true).open(&path).with_context(|| format!("open {}", path.display()))?;
            return Ok((path, file));
        }
    }
    Err(anyhow!("no input device takes force-feedback effects"))
}

fn takes_periodic(dev: &RawDevice) -> bool {
    dev.supported_ff().is_some_and(|ff| ff.contains(evdev::FFEffectCode::FF_PERIODIC))
}

/// What these motors swing at, from the slowest to the fastest a linear motor
/// of this kind has. A number outside it was not in hertz in the first place.
const SWINGS_BETWEEN: (f32, f32) = (20.0, 400.0);

/// The motor's resonant frequency in hertz, from the file the driver says it
/// in. Qualcomm's counts tenths of a hertz in decimal; Cirrus Logic's
/// `f0_stored` is Q14 fixed point in hexadecimal (132.08 Hz reads
/// `0x00208000`, which is 132.08 × 16384). Every reading is tried and the one
/// that lands in range is taken.
fn resonance(file: &str) -> Result<f32> {
    let text = fs::read_to_string(file).with_context(|| format!("read {file}"))?;
    let raw = text.split_whitespace().next().with_context(|| format!("{file} is empty"))?;
    let hex = raw.strip_prefix("0x").or_else(|| raw.starts_with('0').then_some(raw));
    let counted = match hex {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => raw.parse(),
    }
    .with_context(|| format!("{file} holds {text:?}"))?;
    ensure!(counted > 0, "{file} says the motor swings at 0 Hz");
    // Q14 先试：cs40l26 的 `f0_stored` 就是 Q14（0x00208000 → 132.08 Hz），
    // 而 2129920 / 10000 = 213 Hz 也恰好落在范围里，先试旧的会把频率读错近一倍。
    let swept = [counted as f32 / 16_384.0, counted as f32 / 10_000.0, counted as f32 / 10.0]
        .into_iter()
        .find(|hz| (SWINGS_BETWEEN.0..=SWINGS_BETWEEN.1).contains(hz));
    swept.with_context(|| format!("{file} says {counted}, which is no frequency these motors swing at"))
}

/// The period, in whole microseconds, of a swing at `hz`, and never zero.
fn period_of(hz: f32) -> u16 {
    (1_000_000.0 / hz.max(1.0)).round().clamp(1.0, f32::from(u16::MAX)) as u16
}

/// Start the loaded effect in slot `id`.
fn play(dev: &mut File, id: i16) -> io::Result<()> {
    let event = libc::input_event { time: libc::timeval { tv_sec: 0, tv_usec: 0 }, type_: EV_FF, code: id as u16, value: 1 };
    let bytes = unsafe { std::slice::from_raw_parts((&event as *const libc::input_event).cast::<u8>(), std::mem::size_of::<libc::input_event>()) };
    dev.write_all(bytes)
}

/// Take the effect in slot `id` away, which stops it for good.
fn erase(dev: &File, id: i16) -> io::Result<()> {
    // EVIOCRMFF: _IOW('E', 0x81, int)
    let request = (1u32 << 30) | ((std::mem::size_of::<libc::c_int>() as u32) << 16) | (u32::from(b'E') << 8) | 0x81;
    if unsafe { libc::ioctl(dev.as_raw_fd(), request as _, libc::c_int::from(id)) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sine_is_asked_for_at_the_motors_own_period() {
        assert_eq!(period_of(200.0), 5_000);
        assert_eq!(period_of(1_000.0), 1_000);
        assert_eq!(period_of(1_000_000.0), 1, "never zero microseconds");
        assert_eq!(period_of(0.0), 1, "a frequency of nothing is still a period");
    }

    #[test]
    fn the_motors_own_f0_is_read_as_the_q14_it_is() {
        let dir = std::env::temp_dir().join(format!("skyward-haptics-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("f0_stored");
        // 这颗 cs40l26 的实测值：0x00208000 是 132.08 Hz 的 Q14。
        std::fs::write(&file, "00208000\n").unwrap();
        let hz = resonance(file.to_str().unwrap()).unwrap();
        assert!((hz - 132.08).abs() < 0.01, "read {hz} Hz, not the Q14 132.08");
        // Qualcomm 的十进制十分之一赫兹照旧。
        std::fs::write(&file, "1724\n").unwrap();
        assert!((resonance(file.to_str().unwrap()).unwrap() - 172.4).abs() < 0.01);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_slider_moves_the_strength_in_equal_steps() {
        let s = Strength { lightest: 0.25, strongest: 1.0 };
        assert_eq!((share(&s, 0.0), share(&s, 1.0)), (0.25, 1.0));
        assert!((share(&s, 0.5) - 0.5).abs() < 1e-6, "geometric halfway: sqrt(0.25)=0.5");
        assert_eq!((share(&s, -1.0), share(&s, 2.0)), (0.25, 1.0), "no further than its ends");
    }

    #[test]
    fn a_click_comes_up_and_goes_away_within_the_time_it_plays() {
        for share in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
            let length = length_of(share).as_millis() as u16;
            assert!(length >= ATTACK_MS + fade_of(length), "the envelope fits in the click at {share}: {length} ms");
            assert!(length < 120, "a click that long is a buzz: {length} ms at {share}");
        }
    }

    #[test]
    fn a_click_runs_longer_the_further_the_slider_is_pushed() {
        assert_eq!((length_of(0.0).as_millis(), length_of(1.0).as_millis()), (u128::from(LIGHT_CLICK_MS), u128::from(HEAVY_CLICK_MS)));
        let mut last = 0;
        for step in 0..=10 {
            let length = length_of(step as f32 / 10.0).as_millis();
            assert!(length >= last, "the click never gets shorter as the slider goes up: {length} after {last}");
            last = length;
        }
        assert!(HEAVY_CLICK_MS > LIGHT_CLICK_MS);
    }
}
