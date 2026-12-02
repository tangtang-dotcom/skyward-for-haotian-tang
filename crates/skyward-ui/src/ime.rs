//! 键盘上方那条把拼音变成汉字的栏。只在 pinyin-input 打开时存在。

use crate::app::{Action, Hit};
use crate::canvas::Canvas;
use crate::font::Fonts;
use crate::geom::Rect;
use crate::pinyin::Composition;
use crate::theme::Theme;

/// 一屏候选栏放几个候选字。
pub const PER_PAGE: usize = 3;

/// 候选栏在键盘上方占的高度；关掉时为零。
pub fn height(t: &Theme) -> f32 {
    if cfg!(feature = "pinyin-input") {
        t.m.dp(44.0)
    } else {
        0.0
    }
}

/// 在顶边为 `top` 处画候选栏，返回点按结果。
pub fn bar(c: &mut Canvas, t: &Theme, f: &Fonts, ime: &Composition, top: f32) -> Vec<Hit> {
    let mut out = Vec::new();
    if !cfg!(feature = "pinyin-input") {
        return out;
    }
    let (m, pal) = (&t.m, &t.pal);
    let (w, h) = (m.w as f32, m.dp(44.0));
    c.fill_rect(0.0, top, w, h, pal.bg);

    // 左：中/EN 开关。
    let toggle = Rect::new(m.dp(8.0), top, m.dp(52.0), h);
    let ink = if ime.enabled { pal.accent } else { pal.subtitle };
    c.text_center(&f.heading, if ime.enabled { "中" } else { "EN" }, toggle.x + toggle.w / 2.0, top + h / 2.0, m.dp(17.0), ink);
    out.push(Hit { rect: toggle, action: Action::ImeToggle });

    // 中：本页三个候选格。
    let right = w - m.dp(44.0);
    let cell = (right - m.dp(64.0)) / PER_PAGE as f32;
    for (k, cand) in ime.candidates.iter().skip(ime.page * PER_PAGE).take(PER_PAGE).enumerate() {
        let x = m.dp(64.0) + k as f32 * cell;
        let r = Rect::new(x, top, cell, h);
        c.text_vc(&f.body, &cand.text, x + m.dp(10.0), top + h / 2.0, m.dp(17.0), pal.text, Some(cell - m.dp(12.0)));
        out.push(Hit { rect: r, action: Action::ImePick(ime.page * PER_PAGE + k) });
    }

    // 拼写：有候选时小字贴左，没候选时居中大字。
    if !ime.spelling.is_empty() && !ime.candidates.is_empty() {
        c.text_top(&f.value, &ime.spelling, m.dp(70.0), top + m.dp(2.0), m.dp(10.0), pal.subtitle, None);
    } else if !ime.spelling.is_empty() {
        c.text_vc(&f.body, &ime.spelling, m.dp(70.0), top + h / 2.0, m.dp(16.0), pal.text, None);
    }

    // 右：候选多于一页时一个「下一页」箭头。
    if ime.candidates.len() > PER_PAGE {
        let r = Rect::new(w - m.dp(40.0), top, m.dp(40.0), h);
        let (cx, cy) = (r.x + r.w / 2.0, top + h / 2.0);
        let s = m.dp(5.0);
        c.line(cx - s, cy - s, cx + s, cy, m.dp(1.8), pal.text);
        c.line(cx - s, cy + s, cx + s, cy, m.dp(1.8), pal.text);
        out.push(Hit { rect: r, action: Action::ImePage(true) });
    }
    out
}
