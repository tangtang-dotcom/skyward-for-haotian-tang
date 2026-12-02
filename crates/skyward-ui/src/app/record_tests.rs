//! 录屏页那几档：换档、容器切换、秒数，以及开始与停止怎么落到状态上。
use super::*;
use crate::app::testing::*;

#[test]
fn the_container_row_switches_between_avi_and_mp4() {
    let (f, i) = (fonts(), info());
    let mut app = App::new(Screen::Record, W, H, PPD);
    assert_eq!(app.state.record.format, 0, "AVI to begin with");
    // 点「容器」那一行。
    let frame = app.frame(&f, &i);
    let row = frame
        .hits
        .iter()
        .find(|h| h.action == Action::RecordSetting(RecordSetting::Format))
        .expect("the container row is on the page")
        .rect;
    app.touch(Touch::Down(row.x + row.w / 2.0, row.y + row.h / 2.0), &f, 0);
    app.touch(Touch::Up, &f, 0);
    assert_eq!(app.state.record.format, 1, "MP4 after one tap");
    app.act(Action::RecordSetting(RecordSetting::Format), 0);
    assert_eq!(app.state.record.format, 0, "and back to AVI");
}

#[test]
fn the_elapsed_clock_counts_and_holds_while_paused() {
    let mut app = App::new(Screen::Record, W, H, PPD);
    app.state.record.on = true;
    app.state.record.since = 1_000;
    app.tick(1_000);
    assert_eq!(app.state.record.elapsed, "0:00");
    app.tick(4_500);
    assert_eq!(app.state.record.elapsed, "0:03", "3.5 s reads as 0:03");
    // 暂停在第 3 秒，过了 10 秒还是 0:03。
    app.state.record.paused = true;
    app.state.record.paused_at = 4_500;
    app.tick(14_500);
    assert_eq!(app.state.record.elapsed, "0:03", "the pause is not counted");
    // 继续以后从 3 秒接着走。
    app.state.record.held = 10_000;
    app.state.record.paused = false;
    app.tick(16_500);
    assert_eq!(app.state.record.elapsed, "0:05", "carries on from where it stopped");
}

#[test]
fn starting_and_stopping_moves_the_page_between_states() {
    let mut app = App::new(Screen::Record, W, H, PPD);
    assert!(!app.state.record.on, "not recording to begin with");
    let fx = app.act(Action::RecordStart, 0);
    assert!(matches!(fx[..], [Effect::RecordStart]));
    app.record_started("Screenrecord_x.avi".into(), "1440×3200 · q75 · 30 fps · AVI/MJPEG".into(), 1_000);
    assert!(app.state.record.on);
    assert_eq!(app.state.record.file, "Screenrecord_x.avi");
    assert_eq!(app.state.record.spec, "1440×3200 · q75 · 30 fps · AVI/MJPEG");
    let fx = app.act(Action::RecordStop, 5_000);
    assert!(matches!(fx[..], [Effect::RecordStop]));
    app.record_stopped("Screenrecord_x.avi", 4, 5_000);
    assert!(!app.state.record.on);
    assert!(app.state.record.elapsed.is_empty(), "the clock is cleared with the take");
}

#[test]
fn each_choice_steps_through_its_values() {
    let mut app = App::new(Screen::Record, W, H, PPD);
    let (s0, q0, r0) = (app.state.record.scale, app.state.record.quality, app.state.record.fps);
    app.act(Action::RecordSetting(RecordSetting::Scale), 0);
    app.act(Action::RecordSetting(RecordSetting::Quality), 0);
    app.act(Action::RecordSetting(RecordSetting::Fps), 0);
    assert_eq!(app.state.record.scale, (s0 + 1) % crate::record::SCALES.len());
    assert_eq!(app.state.record.quality, (q0 + 1) % crate::record::QUALITIES.len());
    assert_eq!(app.state.record.fps, (r0 + 1) % crate::record::RATES.len());
}

#[test]
fn pausing_toggles_and_the_page_says_so() {
    let mut app = App::new(Screen::Record, W, H, PPD);
    app.state.record.on = true;
    let fx = app.record_paused(2_000);
    assert!(app.state.record.paused);
    assert_eq!(app.state.record.paused_at, 2_000);
    assert!(matches!(fx[..], [Effect::RecordPause(true), Effect::Haptic]));
    let _ = app.record_paused(6_000);
    assert!(!app.state.record.paused);
    assert_eq!(app.state.record.held, 4_000);
}
