//! Reading the charger, from the nodes the kernel gives it: the power going
//! into the battery, the voltage and current it comes at, the protocol
//! negotiated, and what the charger says it is rated for.
//!
//! Nothing here sets a charge limit. The nodes that would hold one are policy
//! votes on this phone rather than figures — `iin_limit` reads
//! `buck eff_client:input_suspend 0`, and a number written to it is refused
//! with `EINVAL` — so the recovery cannot make the phone charge slower, and
//! the page says what the charger is doing rather than pretending to steer it.
//! The charge page's steps start and end Xiaomi's own programs instead, which
//! is what tells the kernel the battery passed its check.

#![allow(dead_code)]
use std::fs;
use std::path::Path;

#[cfg(target_os = "android")]
use skyward_ui::app::ChargeNow;

/// What the charger delivers, as the kernel tells it.
const USB: &str = "/sys/class/power_supply/usb";
/// The battery itself.
const BATTERY: &str = "/sys/class/power_supply/battery";
/// The charger's own side: the protocol it negotiated, and what it says it
/// can give.
const COMMON: &str = "/sys/class/xm_power/charger/charger_common";
/// The fuel gauge's own side: whether the battery passed its check, and the
/// temperature the page watches while it is told that it did.
const GAUGE: &str = "/sys/class/xm_power/fuelgauge/strategy_fg";

/// The least voltage a reading is believed at, in microvolts. The nodes are
/// read while the charger is settling, and a reading of a few millivolts is
/// the node answering before it has anything to say rather than a real
/// measurement.
const LEAST_UV: u64 = 3_000_000;

/// Read the charger: the power going into the battery, the voltage and
/// current it comes at, the protocol negotiated, and what the charger says
/// it is rated for.
///
/// Nothing plugged in reads as `None`, which is what tells the page to forget
/// what the last charge gave: a charger that is present but has no figure for
/// its power yet is a gap in the reading, while an absent one is the end of
/// the charge.
#[cfg(target_os = "android")]
pub fn reading() -> Option<ChargeNow> {
    let volts = read_u64(USB, "voltage_now").filter(|&uv| uv >= LEAST_UV);
    let protocol = read_node(COMMON, "real_type").filter(|s| !s.is_empty() && s != "Unknown");
    // The battery's own side is read whatever the charger's says, since it is
    // the fallback for both whether a charger is attached and what it gives.
    let cell_amps = read_i64(BATTERY, "current_now");
    let cell_volts = read_u64(BATTERY, "voltage_now").filter(|&uv| uv >= LEAST_UV);
    if !present(volts, protocol.as_deref(), cell_amps, cell_volts) {
        return None;
    }
    let amps = read_i64(USB, "current_now").map(|ua| ua.unsigned_abs()).filter(|&ua| ua != 0);
    // The charger's own current is often left at zero — it reports what the
    // port negotiated, not what is flowing — so the battery's own current is
    // what the power is worked out from, and the charger's side only stands in
    // where the battery says nothing. The battery's current is negative while
    // it charges, so the sign is dropped.
    let now = match (cell_amps, cell_volts) {
        (Some(ua), Some(uv)) if ua < 0 => Some(((ua.unsigned_abs() as f64 * uv as f64) / 1e11).round() as u32),
        (Some(_), _) | (None, _) => match (amps, volts) {
            (Some(ua), Some(uv)) => Some(((ua as f64 * uv as f64) / 1e11).round() as u32),
            _ => None,
        },
    };
    Some(ChargeNow {
        now,
        most: now,
        protocol,
        rated: read_u64(COMMON, "power_max").map(|w| w as u32).filter(|&w| w > 0),
        volts: volts.or(cell_volts),
        amps,
    })
}

/// Whether a charger is attached, as the phone's own signals say.
///
/// The battery's `status` is the obvious thing to ask and is the one thing
/// that cannot be trusted here: the battery driver probes before the charger
/// registers its power supply, so `status` reads `Discharging` with a charger
/// on. What is left is what the charger itself reports: a voltage on its own
/// side above the level a dead cable would show, a protocol it has negotiated,
/// or its own word that something is there. The battery's own side stands in
/// where the charger's says nothing at all: a cell taking current at its own
/// voltage is being charged, whatever the charger's nodes answer.
fn present(volts: Option<u64>, protocol: Option<&str>, cell_amps: Option<i64>, cell_volts: Option<u64>) -> bool {
    let attached = read_u64(USB, "present");
    let online = read_i64(USB, "online");
    if attached == Some(0) && online == Some(0) {
        return false;
    }
    if attached == Some(1) || online == Some(1) || volts.is_some() || protocol.is_some() {
        return true;
    }
    // Current into the cell, at a cell's voltage: a phone on its battery alone
    // draws a tenth of an amp at most, and a charger pushes an amp or more.
    cell_amps.is_some_and(|ua| ua <= -CHARGING_UA) && cell_volts.is_some()
}

/// The least current into the cell that is taken for a charge, in microamps:
/// below it the phone is drawing on its battery rather than filling it.
const CHARGING_UA: i64 = 300_000;

/// Say what every node the page reads answers, once, so a phone whose page
/// comes up empty says which node went quiet rather than leaving it to be
/// guessed at.
#[cfg(target_os = "android")]
pub fn describe() {
    let said = |dir: &str, name: &str| read_node(dir, name).unwrap_or_else(|| "?".to_owned());
    let line = format!(
        "charging: usb {} {} {} {} {}; battery {} {} {}; common {} {}",
        said(USB, "voltage_now"),
        said(USB, "current_now"),
        said(USB, "present"),
        said(USB, "online"),
        said(USB, "type"),
        said(BATTERY, "voltage_now"),
        said(BATTERY, "current_now"),
        said(BATTERY, "status"),
        said(COMMON, "real_type"),
        said(COMMON, "power_max"),
    );
    let _ = skyward_sys::kmsg(&line);
}

fn read_node(dir: &str, name: &str) -> Option<String> {
    fs::read_to_string(Path::new(dir).join(name)).ok().map(|s| s.trim().to_owned())
}

fn read_i64(dir: &str, name: &str) -> Option<i64> {
    read_node(dir, name)?.parse().ok()
}

fn read_u64(dir: &str, name: &str) -> Option<u64> {
    read_node(dir, name)?.parse().ok()
}

/// Whether the battery is being told it passed its check.
#[cfg(target_os = "android")]
pub fn fast() -> bool {
    read_u64(GAUGE, "authentic").is_some_and(|v| v != 0)
}

/// The battery's temperature, in tenths of a degree.
#[cfg(target_os = "android")]
pub fn temperature() -> Option<i32> {
    read_i64(BATTERY, "temp").or_else(|| read_i64(GAUGE, "temp")).map(|t| t as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_node_read_back_is_the_value_that_was_written() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("real_type");
        fs::write(&path, "PD_PPS\n").unwrap();
        assert_eq!(read_node(dir.path().to_str().unwrap(), "real_type").as_deref(), Some("PD_PPS"), "trimmed of its newline");
    }

    #[test]
    fn a_node_that_is_not_there_reads_as_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read_node(dir.path().to_str().unwrap(), "absent"), None);
        assert_eq!(read_u64(dir.path().to_str().unwrap(), "absent"), None);
    }

    #[test]
    fn a_node_that_is_not_a_number_reads_as_nothing() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("iin_limit"), "buck eff_client:input_suspend 0\n").unwrap();
        assert_eq!(read_u64(dir.path().to_str().unwrap(), "iin_limit"), None, "a policy vote is not a figure");
    }

    #[test]
    fn a_charger_is_there_when_its_own_side_shows_a_voltage() {
        assert!(present(Some(16_905_000), None, None, None), "a voltage on the charger's side is a charger");
    }

    #[test]
    fn a_charger_that_has_negotiated_a_protocol_is_there_even_with_no_voltage_yet() {
        assert!(present(None, Some("PD_PPS"), None, None), "a protocol named is a charger talking");
    }

    #[test]
    fn a_phone_with_nothing_attached_reads_as_no_charger() {
        assert!(!present(None, None, None, None), "no voltage and no protocol: nothing is there");
        assert!(!present(None, None, Some(-120_000), Some(3_800_000)), "a cell sipping current is the phone itself, not a charger");
    }

    #[test]
    fn a_cell_taking_current_is_a_charge_even_where_the_charger_says_nothing() {
        assert!(present(None, None, Some(-1_500_000), Some(3_900_000)), "an amp into the cell is a charge");
    }
}
