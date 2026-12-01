//! What the charger is doing, as the readings thread reads it: the state the
//! charge page draws and the battery card shows.

use super::*;

/// What the charger was doing as it was read: the power going into the
/// battery now and the most it has given this charge, the protocol it
/// negotiated, and what it says it is rated for.
///
/// None of these are read on the page's own thread: the charger's nodes take
/// milliseconds to answer, so they are read beside the battery on the
/// readings thread and come back with it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChargeNow {
    /// The power going into the battery now, in tenths of a watt.
    pub now: Option<u32>,
    /// The most it has given this charge, in tenths of a watt: kept across
    /// readings, so a charge that settles is not shown as one that never ran
    /// faster.
    pub most: Option<u32>,
    /// The protocol the charger negotiated, as the kernel names it.
    pub protocol: Option<String>,
    /// What the charger says it is rated for, in tenths of a watt.
    pub rated: Option<u32>,
    /// The voltage the charge comes at, in microvolts.
    pub volts: Option<u64>,
    /// The current the charger's own side reports, in microamps.
    pub amps: Option<u64>,
}

impl App {
    /// Take in what the charger was doing as the readings thread read it.
    /// A charger gone reads as the end of the charge, when the states differ
    /// rather than every reading: nothing is redrawn for a charger that was
    /// not there and is not there still.
    pub fn set_charge_state(&mut self, state: Option<ChargeNow>) {
        match state {
            None => {
                if self.state.charge != ChargeNow::default() {
                    self.state.charge = ChargeNow::default();
                    self.refresh();
                }
            }
            Some(mut state) => {
                // The most given this charge stands even as the charge itself
                // settles: otherwise a phone that charged fast and then eased
                // off reads as one that never went fast at all.
                state.most = match (self.state.charge.most, state.now) {
                    (Some(most), Some(now)) => Some(most.max(now)),
                    (most, now) => most.or(now),
                };
                if self.state.charge != state {
                    self.state.charge = state;
                    self.refresh();
                }
            }
        }
    }
}
