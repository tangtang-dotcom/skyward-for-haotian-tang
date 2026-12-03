//! The settings page and the pages under it: its sliders and switches,
//! the language, the time zone, and how long the screen stays on.

use super::*;
use anyhow::{Context, Result};
use jiff::tz::TimeZone;

/// The settings' sliders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slider {
    Brightness,
    /// How strongly the motor taps.
    Vibration,
    /// How warm the battery may get before the charge is stepped down, in
    /// whole degrees Celsius from [`THERMAL_LIMIT_LEAST`] to
    /// [`THERMAL_LIMIT_MOST`].
    ThermalLimit,
    /// 自定义强调色的三个分量（2026-11-28）。
    AccentRed,
    AccentGreen,
    AccentBlue,
    /// 自定义背景色的三个分量（2026-11-28）。
    BackRed,
    BackGreen,
    BackBlue,
    /// 磁贴底色的三个分量（2026-11-28）。
    TileRed,
    TileGreen,
    TileBlue,
    /// 前景有多实：0 全透（只剩壁纸），1 全不透明（2026-11-28）。
    Foreground,
    /// 壁纸压暗与模糊（2026-11-28）。
    WallpaperDim,
    /// 壁纸缩放（2026-11-28）。
    WallpaperZoom,
    /// 壁纸取哪一块（2026-11-28）。
    WallpaperPanX,
    WallpaperPanY,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    Vibrate,
    /// 息屏显示（常亮 AOD）总开关。
    AlwaysOn,
    /// 双击亮屏。
    DoubleTap,
    /// 触控唤醒（点屏幕亮）。
    PanelTaps,
    /// 触控休眠（点屏幕灭）。
    PanelDozes,
    /// Offer internal storage to a computer over USB.
    FileTransfer,
    /// Compress a backup.
    Compress,
    /// Read a backup back once it is written.
    Verify,
    /// Run a zip's install script only if the zip was signed with one of
    /// the phone's update keys.
    Signature,
    /// Write Skyward back into the recovery partitions an install writes
    /// over.
    KeepRecovery,
    /// Keep the screen lock that opened the user's files for the starts that
    /// follow.
    Remember,
    Wlan,
    /// Open the WLAN as the recovery starts.
    WlanAuto,
    /// Keep the password of the network joined last, beside the network.
    WlanKeep,
    /// Show the password typed rather than a dot for each character.
    ShowPassword,
    /// How fast the phone is let to charge, as one of the three steps the
    /// charge page offers. The programs that settle it are started as the
    /// recovery comes up, so the step reaches the phone at the next start.
    ChargeStep(ChargeMode),
    /// Step the charge down a step when the battery gets warmer than the
    /// limit the slider sets, and start the recovery again to do it.
    ThermalGuard,
    /// Keep the time zone the installed system is set to.
    SystemTimeZone,
    /// 记住每一栏打开还是折着：开着就按上次的来，关掉就每次起来全折起
    /// （同步自 Ff428，2026-11-28）。
    HomeOpen,
}

/// Which root manager patches the new slot after an install. Only one may
/// be installed, so only one may be chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AutoRoot {
    #[default]
    None,
    KernelSu,
    Magisk,
}

impl AutoRoot {
    pub fn name(self) -> &'static str {
        match self {
            AutoRoot::None => "none",
            AutoRoot::KernelSu => "kernelsu",
            AutoRoot::Magisk => "magisk",
        }
    }

    /// 点一下换下一个：关 → KernelSU → Magisk → 关。
    pub fn next(self) -> AutoRoot {
        match self {
            AutoRoot::None => AutoRoot::KernelSu,
            AutoRoot::KernelSu => AutoRoot::Magisk,
            AutoRoot::Magisk => AutoRoot::None,
        }
    }

    pub fn named(name: &str) -> Option<AutoRoot> {
        match name {
            "none" => Some(AutoRoot::None),
            "kernelsu" => Some(AutoRoot::KernelSu),
            "magisk" => Some(AutoRoot::Magisk),
            _ => None,
        }
    }
}

/// How long the screen stays on with nothing touched, in milliseconds, in
/// the order the page lists them; `None` keeps it on.
pub const SCREEN_OFF: [Option<u64>; 7] = [Some(15_000), Some(30_000), Some(60_000), Some(120_000), Some(300_000), Some(600_000), None];

/// A part of the world the time zone page lists its zones under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Americas,
    EuropeAfrica,
    /// Eleven zones of one country, which its people look for under it.
    Russia,
    Asia,
    Oceania,
}

impl Region {
    /// The regions, in the order the time zone page lists them.
    pub const ALL: [Region; 5] = [Region::Americas, Region::EuropeAfrica, Region::Russia, Region::Asia, Region::Oceania];

    pub fn name(self) -> Text {
        match self {
            Region::Americas => texts::time_zone::region::AMERICAS,
            Region::EuropeAfrica => texts::time_zone::region::EUROPE_AFRICA,
            Region::Russia => texts::time_zone::region::RUSSIA,
            Region::Asia => texts::time_zone::region::ASIA,
            Region::Oceania => texts::time_zone::region::OCEANIA,
        }
    }
}

/// A time zone the clock and the times on the pages can keep.
#[derive(Clone, Copy, Debug)]
pub struct Zone {
    pub name: Text,
    /// The cities it is known by.
    pub cities: Text,
    /// Its name in the tz database, whose rules it keeps.
    pub tz: &'static str,
    /// The other names in the tz database whose places keep the same time
    /// under the zone's name: a system set to one of them shows as the
    /// zone, and keeps the rules of the name it is set to.
    pub also: &'static [&'static str],
    /// The part of the world its page lists it under; none for the one
    /// zone that is no place's own.
    pub region: Option<Region>,
}

const fn zone(region: Region, name: Text, cities: Text, tz: &'static str, also: &'static [&'static str]) -> Zone {
    Zone { name, cities, tz, also, region: Some(region) }
}

/// The time zones the clock and the times on the pages can keep, each
/// region's from west to east.
pub static TIME_ZONES: [Zone; 62] = {
    use texts::time_zone::{cities as c, name as n};
    use Region::{Americas, Asia, EuropeAfrica, Oceania, Russia};
    [
        zone(Americas, n::HAWAII, c::HAWAII, "Pacific/Honolulu", &[]),
        zone(Americas, n::ALASKA, c::ALASKA, "America/Anchorage", &["America/Juneau", "America/Sitka", "America/Nome"]),
        zone(Americas, n::US_PACIFIC, c::US_PACIFIC, "America/Los_Angeles", &["America/Tijuana"]),
        zone(Americas, n::US_MOUNTAIN, c::US_MOUNTAIN, "America/Denver", &["America/Boise"]),
        zone(Americas, n::US_CENTRAL, c::US_CENTRAL, "America/Chicago", &["America/Menominee"]),
        zone(Americas, n::MEXICO, c::MEXICO, "America/Mexico_City", &["America/Monterrey", "America/Merida"]),
        zone(Americas, n::US_EASTERN, c::US_EASTERN, "America/New_York", &["America/Toronto", "America/Detroit"]),
        zone(Americas, n::COLOMBIA, c::COLOMBIA, "America/Bogota", &[]),
        zone(Americas, n::PERU, c::PERU, "America/Lima", &[]),
        zone(Americas, n::VENEZUELA, c::VENEZUELA, "America/Caracas", &[]),
        zone(Americas, n::AMAZON, c::AMAZON, "America/Manaus", &["America/Porto_Velho", "America/Boa_Vista", "America/Cuiaba", "America/Campo_Grande"]),
        zone(Americas, n::CHILE, c::CHILE, "America/Santiago", &[]),
        zone(
            Americas,
            n::BRASILIA,
            c::BRASILIA,
            "America/Sao_Paulo",
            &["America/Bahia", "America/Fortaleza", "America/Recife", "America/Belem", "America/Maceio", "America/Araguaina", "America/Santarem"],
        ),
        zone(
            Americas,
            n::ARGENTINA,
            c::ARGENTINA,
            "America/Argentina/Buenos_Aires",
            &["America/Buenos_Aires", "America/Argentina/Cordoba", "America/Cordoba", "America/Argentina/Mendoza", "America/Mendoza"],
        ),
        zone(EuropeAfrica, n::BRITAIN, c::BRITAIN, "Europe/London", &["Europe/Belfast", "Europe/Jersey", "Europe/Guernsey", "Europe/Isle_of_Man"]),
        zone(
            EuropeAfrica,
            n::CENTRAL_EUROPE,
            c::CENTRAL_EUROPE,
            "Europe/Berlin",
            &[
                "Europe/Paris",
                "Europe/Rome",
                "Europe/Madrid",
                "Europe/Warsaw",
                "Europe/Amsterdam",
                "Europe/Brussels",
                "Europe/Vienna",
                "Europe/Zurich",
                "Europe/Prague",
                "Europe/Budapest",
                "Europe/Stockholm",
                "Europe/Oslo",
                "Europe/Copenhagen",
                "Europe/Belgrade",
                "Europe/Zagreb",
                "Europe/Ljubljana",
                "Europe/Bratislava",
                "Europe/Luxembourg",
                "Europe/Malta",
                "Europe/Monaco",
                "Europe/Tirane",
                "Europe/Sarajevo",
                "Europe/Skopje",
                "Europe/Podgorica",
                "Europe/Vaduz",
                "Europe/Andorra",
                "Europe/San_Marino",
                "Europe/Vatican",
                "Europe/Busingen",
                "Europe/Gibraltar",
            ],
        ),
        zone(
            EuropeAfrica,
            n::WEST_AFRICA,
            c::WEST_AFRICA,
            "Africa/Lagos",
            &[
                "Africa/Kinshasa",
                "Africa/Luanda",
                "Africa/Douala",
                "Africa/Libreville",
                "Africa/Niamey",
                "Africa/Ndjamena",
                "Africa/Brazzaville",
                "Africa/Bangui",
                "Africa/Malabo",
                "Africa/Porto-Novo",
            ],
        ),
        zone(
            EuropeAfrica,
            n::EASTERN_EUROPE,
            c::EASTERN_EUROPE,
            "Europe/Kyiv",
            &[
                "Europe/Kiev",
                "Europe/Athens",
                "Europe/Helsinki",
                "Europe/Bucharest",
                "Europe/Sofia",
                "Europe/Riga",
                "Europe/Vilnius",
                "Europe/Tallinn",
                "Europe/Mariehamn",
                "Asia/Nicosia",
                "Europe/Nicosia",
                "Europe/Uzhgorod",
                "Europe/Zaporozhye",
            ],
        ),
        zone(EuropeAfrica, n::EGYPT, c::EGYPT, "Africa/Cairo", &[]),
        zone(EuropeAfrica, n::SOUTH_AFRICA, c::SOUTH_AFRICA, "Africa/Johannesburg", &["Africa/Maseru", "Africa/Mbabane"]),
        zone(EuropeAfrica, n::TURKEY, c::TURKEY, "Europe/Istanbul", &["Asia/Istanbul", "Turkey"]),
        zone(
            EuropeAfrica,
            n::EAST_AFRICA,
            c::EAST_AFRICA,
            "Africa/Nairobi",
            &["Africa/Addis_Ababa", "Africa/Dar_es_Salaam", "Africa/Kampala", "Africa/Mogadishu", "Africa/Djibouti", "Africa/Asmara"],
        ),
        zone(Russia, n::KALININGRAD, c::KALININGRAD, "Europe/Kaliningrad", &[]),
        zone(Russia, n::MOSCOW, c::MOSCOW, "Europe/Moscow", &["Europe/Kirov", "Europe/Volgograd", "W-SU"]),
        zone(Russia, n::SAMARA, c::SAMARA, "Europe/Samara", &["Europe/Astrakhan", "Europe/Saratov", "Europe/Ulyanovsk"]),
        zone(Russia, n::YEKATERINBURG, c::YEKATERINBURG, "Asia/Yekaterinburg", &[]),
        zone(Russia, n::OMSK, c::OMSK, "Asia/Omsk", &[]),
        zone(Russia, n::KRASNOYARSK, c::KRASNOYARSK, "Asia/Krasnoyarsk", &["Asia/Novosibirsk", "Asia/Novokuznetsk", "Asia/Barnaul", "Asia/Tomsk"]),
        zone(Russia, n::IRKUTSK, c::IRKUTSK, "Asia/Irkutsk", &[]),
        zone(Russia, n::YAKUTSK, c::YAKUTSK, "Asia/Yakutsk", &["Asia/Chita", "Asia/Khandyga"]),
        zone(Russia, n::VLADIVOSTOK, c::VLADIVOSTOK, "Asia/Vladivostok", &["Asia/Ust-Nera"]),
        zone(Russia, n::MAGADAN, c::MAGADAN, "Asia/Magadan", &["Asia/Sakhalin", "Asia/Srednekolymsk"]),
        zone(Russia, n::KAMCHATKA, c::KAMCHATKA, "Asia/Kamchatka", &["Asia/Anadyr"]),
        zone(Asia, n::ISRAEL, c::ISRAEL, "Asia/Jerusalem", &["Asia/Tel_Aviv", "Israel"]),
        zone(Asia, n::ARABIA, c::ARABIA, "Asia/Riyadh", &["Asia/Kuwait", "Asia/Qatar", "Asia/Bahrain", "Asia/Baghdad", "Asia/Aden"]),
        zone(Asia, n::IRAN, c::IRAN, "Asia/Tehran", &["Iran"]),
        zone(Asia, n::GULF, c::GULF, "Asia/Dubai", &["Asia/Muscat"]),
        zone(Asia, n::PAKISTAN, c::PAKISTAN, "Asia/Karachi", &[]),
        zone(Asia, n::UZBEKISTAN, c::UZBEKISTAN, "Asia/Tashkent", &["Asia/Samarkand"]),
        zone(
            Asia,
            n::KAZAKHSTAN,
            c::KAZAKHSTAN,
            "Asia/Almaty",
            &["Asia/Qyzylorda", "Asia/Aqtobe", "Asia/Aqtau", "Asia/Atyrau", "Asia/Oral", "Asia/Qostanay"],
        ),
        zone(Asia, n::INDIA, c::INDIA, "Asia/Kolkata", &["Asia/Calcutta"]),
        zone(Asia, n::NEPAL, c::NEPAL, "Asia/Kathmandu", &["Asia/Katmandu"]),
        zone(Asia, n::BANGLADESH, c::BANGLADESH, "Asia/Dhaka", &["Asia/Dacca"]),
        zone(Asia, n::MYANMAR, c::MYANMAR, "Asia/Yangon", &["Asia/Rangoon"]),
        zone(Asia, n::INDOCHINA, c::INDOCHINA, "Asia/Bangkok", &["Asia/Ho_Chi_Minh", "Asia/Saigon", "Asia/Phnom_Penh", "Asia/Vientiane"]),
        zone(Asia, n::INDONESIA_WESTERN, c::INDONESIA_WESTERN, "Asia/Jakarta", &["Asia/Pontianak"]),
        zone(Asia, n::CHINA, c::CHINA, "Asia/Shanghai", &["Asia/Chongqing", "Asia/Chungking", "Asia/Harbin", "PRC"]),
        zone(Asia, n::HONG_KONG, c::HONG_KONG, "Asia/Hong_Kong", &["Hongkong"]),
        zone(Asia, n::TAIPEI, c::TAIPEI, "Asia/Taipei", &["ROC"]),
        zone(Asia, n::SINGAPORE, c::SINGAPORE, "Asia/Singapore", &["Asia/Kuala_Lumpur", "Asia/Kuching", "Singapore"]),
        zone(Asia, n::PHILIPPINES, c::PHILIPPINES, "Asia/Manila", &[]),
        zone(Asia, n::INDONESIA_CENTRAL, c::INDONESIA_CENTRAL, "Asia/Makassar", &["Asia/Ujung_Pandang"]),
        zone(Asia, n::JAPAN, c::JAPAN, "Asia/Tokyo", &["Japan"]),
        zone(Asia, n::KOREA, c::KOREA, "Asia/Seoul", &["ROK"]),
        zone(Asia, n::INDONESIA_EASTERN, c::INDONESIA_EASTERN, "Asia/Jayapura", &[]),
        zone(Oceania, n::AUSTRALIA_WESTERN, c::AUSTRALIA_WESTERN, "Australia/Perth", &["Australia/West"]),
        zone(Oceania, n::AUSTRALIA_CENTRAL_STANDARD, c::AUSTRALIA_CENTRAL_STANDARD, "Australia/Darwin", &["Australia/North"]),
        zone(Oceania, n::AUSTRALIA_CENTRAL, c::AUSTRALIA_CENTRAL, "Australia/Adelaide", &["Australia/South", "Australia/Broken_Hill"]),
        zone(Oceania, n::AUSTRALIA_EASTERN_STANDARD, c::AUSTRALIA_EASTERN_STANDARD, "Australia/Brisbane", &["Australia/Queensland", "Australia/Lindeman"]),
        zone(
            Oceania,
            n::AUSTRALIA_EASTERN,
            c::AUSTRALIA_EASTERN,
            "Australia/Sydney",
            &["Australia/Melbourne", "Australia/Canberra", "Australia/Hobart", "Australia/ACT", "Australia/NSW", "Australia/Victoria", "Australia/Tasmania"],
        ),
        zone(Oceania, n::NEW_ZEALAND, c::NEW_ZEALAND, "Pacific/Auckland", &["NZ"]),
        Zone {
            name: n::UTC,
            cities: same("UTC"),
            tz: UTC,
            also: &["Etc/UTC", "Etc/UCT", "UCT", "Etc/Universal", "Universal", "Etc/Zulu", "Zulu", "Etc/GMT", "GMT", "Etc/Greenwich", "Greenwich"],
            region: None,
        },
    ]
};

/// The name of Coordinated Universal Time in the tz database.
pub const UTC: &str = "UTC";

/// The zone the clock keeps until the installed system's is known or
/// another is chosen, by its name in the tz database.
pub const FIRST_ZONE: &str = "Asia/Shanghai";

/// Where the zone the tz database names `tz` is in [`TIME_ZONES`], by its
/// own name or one of those that keep its time under its name.
pub fn listed(tz: &str) -> Option<usize> {
    TIME_ZONES.iter().position(|zone| zone.tz == tz || zone.also.contains(&tz))
}

/// The time zone the installed system is set to.
#[derive(Clone, Debug, PartialEq)]
pub struct SystemZone {
    /// Its name in the tz database.
    pub name: String,
    pub rules: TimeZone,
}

impl SystemZone {
    /// The zone the tz database names `name`, with the rules the recovery
    /// carries for it.
    pub fn named(name: &str) -> Result<SystemZone> {
        let rules = TimeZone::get(name).with_context(|| format!("the recovery carries no rules for the time zone {name:?}"))?;
        Ok(SystemZone { name: name.to_string(), rules })
    }
}

impl State {
    /// The installed system's time zone, while the clock keeps it.
    pub fn followed(&self) -> Option<&SystemZone> {
        self.system_zone.as_ref().filter(|_| self.follow_system_zone)
    }

    /// The rules of the zone the clock and the times on the pages keep:
    /// the installed system's while it is followed and known, and the one
    /// chosen otherwise.
    pub fn zone(&self) -> &TimeZone {
        match self.followed() {
            Some(system) => &system.rules,
            None => fmt::rules(self.time_zone),
        }
    }

    /// Where the zone the clock keeps is in [`TIME_ZONES`]; none for a
    /// zone of the installed system's that is not listed.
    pub fn zone_listed(&self) -> Option<usize> {
        match self.followed() {
            Some(system) => listed(&system.name),
            None => Some(self.time_zone),
        }
    }

    /// What the zone the clock keeps is called: its name where it is
    /// listed, and otherwise the name the tz database gives it.
    pub fn zone_name(&self) -> &str {
        match (self.zone_listed(), self.followed()) {
            (Some(at), _) => self.lang.pick(TIME_ZONES[at].name),
            (None, Some(system)) => &system.name,
            (None, None) => unreachable!("a zone chosen is one listed"),
        }
    }
}

impl App {
    /// 存储里的布局文件读到了（2026-11-27）。
    pub fn layouts_listed(&mut self, files: Result<Vec<crate::layout::File>, String>, now: u64) {
        if let Err(why) = &files {
            self.report(why, now);
        }
        self.state.layouts = Some(files);
        self.refresh();
    }

    /// 导出布局有了结果（2026-11-27）。
    pub fn layout_exported(&mut self, result: Result<String, String>, now: u64) {
        let l = self.state.lang;
        let message = match result {
            Ok(path) => format!("{} {path}", l.pick(["布局已导出到", "佈局已匯出到", "The layout is written to"])),
            Err(why) => why,
        };
        self.report(&message, now);
        self.refresh();
    }

    /// 后台开始列目录了：页面先显示「正在读」（2026-11-28）。
    pub fn listing_started(&mut self, folder: String) {
        let shown = self.state.folder_mut(self.screen());
        shown.path = folder;
        shown.entries = Ok(Vec::new());
        self.refresh();
    }


    /// 壁纸文件夹列完了（2026-11-28）：`note` 是列不出来时的那句话。
    pub fn wallpaper_files(&mut self, files: Vec<String>, note: Option<String>) {
        self.state.wallpaper_dir_files = files;
        self.state.wallpaper_dir_note = note;
        self.refresh();
    }

    /// 挑壁纸页的缩略图解好了，存起来（2026-11-28）。
    pub fn thumb_ready(&mut self, at: usize, paper: crate::wallpaper::Wallpaper) {
        self.state.wallpaper_thumbs.insert(at, paper);
        // 缩略图是算好了才送进来的：不标脏这一帧就不会重画，卡片一直空着
        // （2026-11-28 真机：四张卡片只有数字没有图）。
        self.refresh();
    }

    /// 壁纸读好了（2026-11-28）。
    pub fn wallpaper_read(&mut self, result: Result<crate::wallpaper::Wallpaper, String>, now: u64) {
        match result {
            Ok(paper) => {
                self.state.wallpaper_paper = Some(paper);
            }
            Err(why) => {
                // 读不了就把路径也清掉，免得下次开机又试一遍。
                self.state.wallpaper_file = None;
                self.state.wallpaper_paper = None;
                self.report(&why, now);
            }
        }
        self.refresh();
    }

    /// 导入布局有了结果（2026-11-27）。
    pub fn layout_imported(&mut self, result: Result<(), String>, now: u64) {
        let l = self.state.lang;
        let message = match result {
            Ok(()) => l.pick(["布局已导入", "佈局已匯入", "The layout is in"]).to_string(),
            Err(why) => why,
        };
        self.report(&message, now);
        self.refresh();
    }

    /// The installed system is set to the time zone the tz database names
    /// `name`: the clock keeps it while the system's zone is followed.
    pub fn set_system_zone(&mut self, name: &str) -> Result<()> {
        let zone = SystemZone::named(name)?;
        if self.state.system_zone.as_ref() != Some(&zone) {
            self.state.system_zone = Some(zone);
            self.refresh();
        }
        Ok(())
    }

    /// The time is `unix`, in Unix seconds. The time zone pages tell how
    /// far each zone is from UTC now, to the minute, and are drawn again
    /// when a zone's clocks go forward or back.
    pub fn set_now(&mut self, unix: i64) {
        let minute = unix - unix.rem_euclid(60);
        if minute == self.state.now {
            return;
        }
        let before = self.offsets();
        self.state.now = minute;
        if matches!(self.screen(), Screen::TimeZone | Screen::TimeZones(_)) && self.offsets() != before {
            self.refresh();
        }
    }

    /// How far from UTC each zone the time zone pages tell of is now.
    fn offsets(&self) -> Vec<i32> {
        let now = self.state.now;
        let listed = (0..TIME_ZONES.len()).map(|at| fmt::utc_offset_seconds(now, fmt::rules(at)));
        listed.chain(self.state.system_zone.iter().map(|system| fmt::utc_offset_seconds(now, &system.rules))).collect()
    }

    pub(super) fn set_slider(&mut self, t: &Theme, which: Slider, track: Rect, x: f32) {
        self.set_level(t, which, track, (x - track.x) / track.w);
    }

    /// 当前背景色：主人没起就用这个主题自带的。
    pub fn background_of(background: Option<(u8, u8, u8)>, theme: u8) -> (u8, u8, u8) {
        background.unwrap_or_else(|| {
            let t = match theme {
                1 => crate::theme::Theme::dark(1, 1, 1.0),
                2 => crate::theme::Theme::glass(1, 1, 1.0),
                3 => crate::theme::Theme::dusk(1, 1, 1.0),
                _ => crate::theme::Theme::light(1, 1, 1.0),
            };
            (t.pal.bg.r, t.pal.bg.g, t.pal.bg.b)
        })
    }

    /// 当前强调色：主人没起就用亮色主题自带的。
    pub fn accent_of(accent: Option<(u8, u8, u8)>) -> (u8, u8, u8) {
        accent.unwrap_or_else(|| {
            let a = crate::theme::Theme::light(1, 1, 1.0).pal.accent;
            (a.r, a.g, a.b)
        })
    }

    /// 磁贴底色：主人没起就用控制中心原来那个中性深灰。
    pub fn tile_of(tile_tint: Option<(u8, u8, u8)>) -> (u8, u8, u8) {
        tile_tint.unwrap_or((53, 53, 55))
    }

    /// Where a slider stands, as a share of its span.
    pub(super) fn level(&self, which: Slider) -> f32 {
        match which {
            Slider::Brightness => self.state.brightness,
            Slider::Vibration => self.state.vibration,
            Slider::ThermalLimit => {
                let span = f32::from(THERMAL_LIMIT_MOST - THERMAL_LIMIT_LEAST);
                (f32::from(self.state.thermal_limit - THERMAL_LIMIT_LEAST) / span).clamp(0.0, 1.0)
            }
            Slider::AccentRed | Slider::AccentGreen | Slider::AccentBlue => {
                let (r, g, b) = Self::accent_of(self.state.accent);
                let at = match which {
                    Slider::AccentRed => r,
                    Slider::AccentGreen => g,
                    _ => b,
                };
                f32::from(at) / 255.0
            }
            Slider::BackRed | Slider::BackGreen | Slider::BackBlue => {
                let (r, g, b) = Self::background_of(self.state.background, self.state.theme);
                let at = match which {
                    Slider::BackRed => r,
                    Slider::BackGreen => g,
                    _ => b,
                };
                f32::from(at) / 255.0
            }
            Slider::TileRed | Slider::TileGreen | Slider::TileBlue => {
                let (r, g, b) = Self::tile_of(self.state.tile_tint);
                let at = match which {
                    Slider::TileRed => r,
                    Slider::TileGreen => g,
                    _ => b,
                };
                f32::from(at) / 255.0
            }
            Slider::Foreground => self.state.foreground,
            Slider::WallpaperDim => self.state.wallpaper_dim,
            // 缩放 1..4，滑杆上按 0..1 摆。
            Slider::WallpaperZoom => (self.state.wallpaper_zoom - 1.0) / 3.0,
            Slider::WallpaperPanX => self.state.wallpaper_pan_x,
            Slider::WallpaperPanY => self.state.wallpaper_pan_y,
        }
    }

    /// Set a slider to `level` of its span, the brightness no lower than
    /// its floor, and draw the slider at `track` on the page again.
    pub(super) fn set_level(&mut self, t: &Theme, which: Slider, track: Rect, level: f32) {
        let level = level.clamp(0.0, 1.0);
        // 颜色滑杆一拖，整套主题的墨色与卡片都跟着变（`App::theme()` 按底色
        // 重算），所以不能只重画滑杆那一块：整页标脏，下一帧一起画，否则
        // 会看到色样变了、别的没变（2026-11-28）。
        let recolours = matches!(
            which,
            Slider::AccentRed
                | Slider::AccentGreen
                | Slider::AccentBlue
                | Slider::BackRed
                | Slider::BackGreen
                | Slider::BackBlue
                | Slider::TileRed
                | Slider::TileGreen
                | Slider::TileBlue
        );
        if recolours {
            // 只改状态、标脏；拖动中的重画交给下一帧，避免每次 Move 都整页
            // 重画两遍（一遍这里、一遍 compose）。
            self.state.accent = match which {
                Slider::AccentRed | Slider::AccentGreen | Slider::AccentBlue => {
                    let (r, g, b) = Self::accent_of(self.state.accent);
                    let part = (level * 255.0).round() as u8;
                    Some(match which {
                        Slider::AccentRed => (part, g, b),
                        Slider::AccentGreen => (r, part, b),
                        _ => (r, g, part),
                    })
                }
                _ => self.state.accent,
            };
            self.state.background = match which {
                Slider::BackRed | Slider::BackGreen | Slider::BackBlue => {
                    let (r, g, b) = Self::background_of(self.state.background, self.state.theme);
                    let part = (level * 255.0).round() as u8;
                    Some(match which {
                        Slider::BackRed => (part, g, b),
                        Slider::BackGreen => (r, part, b),
                        _ => (r, g, part),
                    })
                }
                _ => self.state.background,
            };
            self.state.tile_tint = match which {
                Slider::TileRed | Slider::TileGreen | Slider::TileBlue => {
                    let (r, g, b) = Self::tile_of(self.state.tile_tint);
                    let part = (level * 255.0).round() as u8;
                    Some(match which {
                        Slider::TileRed => (part, g, b),
                        Slider::TileGreen => (r, part, b),
                        _ => (r, g, part),
                    })
                }
                _ => self.state.tile_tint,
            };
            // 颜色一变整套主题都变（`App::theme()` 按底色重算墨色与卡片），
            // 缓存的那一帧必须丢掉，否则画面还是旧的——只标 dirty 不够，
            // `compose` 会直接复用旧帧（2026-11-28 真机：颜色滑杆看着不跟手）。
            self.refresh();
            return;
        }
        if matches!(
            which,
            Slider::Foreground
                | Slider::WallpaperDim
                | Slider::WallpaperZoom
                | Slider::WallpaperPanX
                | Slider::WallpaperPanY
        ) {
            match which {
                Slider::Foreground => self.state.foreground = level,
                Slider::WallpaperDim => self.state.wallpaper_dim = level,
                // 缩放不改原图，按 1..4 重新采样一次（不碰磁盘）。
                Slider::WallpaperZoom => self.state.wallpaper_zoom = 1.0 + level * 3.0,
                Slider::WallpaperPanX => self.state.wallpaper_pan_x = level,
                _ => self.state.wallpaper_pan_y = level,
            }
            // 缩放与平移都不碰磁盘：按原图重新采一次。
            {
                let (z, px, py) = (self.state.wallpaper_zoom, self.state.wallpaper_pan_x, self.state.wallpaper_pan_y);
                if let Some(paper) = &self.state.wallpaper_paper {
                    self.state.wallpaper_paper = Some(paper.placed(z, px, py));
                }

            }
            // 壁纸那几根也一样：改的是铺在最底下那一层，缓存帧必须丢掉。
            self.refresh();
            return;
        }
        if which == Slider::ThermalLimit {
            // The limit is a whole degree, so the slider lands on one rather
            // than between two: the span is short, and half a degree either
            // way would be a limit the page could not name.
            let span = f32::from(THERMAL_LIMIT_MOST - THERMAL_LIMIT_LEAST);
            let step = (level * span).round() as u8;
            self.state.thermal_limit = (THERMAL_LIMIT_LEAST + step).min(THERMAL_LIMIT_MOST);
            let value = self.level(which);
            if let Some(fr) = self.frame.as_mut() {
                fr.canvas.fill_rect(track.x, track.y, track.w, track.h, t.pal.card);
                widgets::slider(&mut fr.canvas, t, track.x, track.y, track.w, value);
            }
            self.layer = None;
            return;
        }
        let value = match which {
            Slider::Brightness => &mut self.state.brightness,
            Slider::Vibration => &mut self.state.vibration,
            Slider::ThermalLimit => unreachable!("a temperature limit is a whole degree, set above"),
            Slider::AccentRed | Slider::AccentGreen | Slider::AccentBlue => {
                unreachable!("a colour component is a whole number, set above")
            }
            Slider::TileRed | Slider::TileGreen | Slider::TileBlue => {
                unreachable!("a colour component is a whole number, set above")
            }
            Slider::BackRed | Slider::BackGreen | Slider::BackBlue => {
                unreachable!("a background component is a whole number, set above")
            }
            Slider::Foreground
            | Slider::WallpaperDim
            | Slider::WallpaperZoom
            | Slider::WallpaperPanX
            | Slider::WallpaperPanY => unreachable!("set above"),
        };
        *value = level.clamp(if which == Slider::Brightness { MIN_BRIGHTNESS } else { 0.0 }, 1.0);
        let value = *value;
        if let Some(fr) = self.frame.as_mut() {
            fr.canvas.fill_rect(track.x, track.y, track.w, track.h, t.pal.card);
            widgets::slider(&mut fr.canvas, t, track.x, track.y, track.w, value);
        }
        self.layer = None;
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::*;

    #[test]
    fn the_about_pages_cards_follow_the_foreground_too() {
        // 关于本机那几张卡片走 `hero.card`：前景调薄时它必须一起透，否则
        // 滑杆拉到底看着还是实的（2026-11-29 主人）。
        let mut app = App::new(Screen::About, W, H, PPD);
        let paper = crate::wallpaper::Wallpaper {
            w: 8,
            h: 8,
            rgba: vec![128; 8 * 8 * 4],
            source: std::sync::Arc::new(crate::wallpaper::Source { w: 8, h: 8, channels: 4, pixels: vec![128; 8 * 8 * 4] }),
            pan_x: 0.5,
            pan_y: 0.5,
            softened: Default::default(),
        };
        app.state.wallpaper_paper = Some(paper);
        app.state.foreground = 1.0;
        assert_eq!(app.theme().hero.card.a, 255, "全实的前景，卡片也全实");
        app.state.foreground = 0.25;
        let faint = app.theme().hero.card.a;
        assert!(faint < 100, "前景薄了卡片跟着透：alpha = {faint}");
        assert_eq!(app.theme().pal.card.a, faint, "与页面卡片同一档");
    }

    #[test]
    fn the_file_transfer_switch_has_the_runtime_follow_it() {
        let (f, i) = (fonts(), info());
        // 文件传输在首页是一条「点进去」的条目，开关在它自己的页上（2026-11-27）。
        let mut app = App::new(Screen::Home, W, H, PPD);
        assert!(app.state.file_transfer, "on until turned off");
        tap(&mut app, &f, &i, Action::Open(Screen::FileTransfer));
        assert_eq!(app.screen(), Screen::FileTransfer, "the entry opens its own page");
        let tap_switch = |app: &mut App, now: u64| -> Vec<Effect> {
            let fr = app.frame(&f, &i);
            let hit = fr
                .hits
                .iter()
                .find(|h| h.action == Action::Toggle(Switch::FileTransfer))
                .expect("the switch is on the file transfer page");
            let (x, y) = hit.rect.centre();
            let mut fx = app.touch(Touch::Down(x, y), &f, now);
            fx.extend(app.touch(Touch::Up, &f, now));
            fx
        };
        assert_eq!(tap_switch(&mut app, 2000), [Effect::FileTransfer(false)]);
        assert!(!app.state.file_transfer);
        assert_eq!(tap_switch(&mut app, 3000), [Effect::FileTransfer(true)]);
        app.file_transfer_failed(false, "无法开启文件传输", 4000);
        assert!(!app.state.file_transfer, "the switch shows how it stands");
    }

    #[test]
    fn an_entry_can_wear_a_name_of_its_own() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::HomeOrder, W, H, PPD);
        // 排序页每一条右边有铅笔，点它进名字页（2026-11-27）。
        tap(&mut app, &f, &i, Action::EntryRename(Entry::FileTransfer));
        assert_eq!(app.screen(), Screen::EntryName);
        assert_eq!(app.state.entry_name, "", "no name of its own yet");
        app.state.entry_name = "手机互传".into();
        tap(&mut app, &f, &i, Action::Type(Cap::Enter));
        assert_eq!(app.screen(), Screen::HomeOrder, "saving goes back to where it came from");
        assert_eq!(app.state.entry_names.get("file_transfer").map(String::as_str), Some("手机互传"));
        assert_eq!(
            Entry::FileTransfer.shown(app.state.lang, &app.state.entry_names),
            "手机互传",
            "the home page wears the new name"
        );
        // 设置里也留得住，下次开机还是这个名字。
        let kept = crate::settings::Settings::of(&app.state);
        assert_eq!(kept.entry_names.get("file_transfer").map(String::as_str), Some("手机互传"));
        // 再进去，框里就是它现在穿的名字；清空保存就回到自己的名字。
        tap(&mut app, &f, &i, Action::EntryRename(Entry::FileTransfer));
        assert_eq!(app.state.entry_name, "手机互传", "the field starts at the name it wears");
        app.state.entry_name.clear();
        tap(&mut app, &f, &i, Action::Type(Cap::Enter));
        assert!(!app.state.entry_names.contains_key("file_transfer"), "empty goes back to its own name");
        // 名字页上点输入框不会把界面停掉：那里的 TypeInto 没有格可指（2026-11-27 的闪退）。
        tap(&mut app, &f, &i, Action::EntryRename(Entry::FileTransfer));
        tap(&mut app, &f, &i, Action::TypeInto(Field::Name));
        assert_eq!(app.screen(), Screen::EntryName, "tapping the field keeps the page");
        app.state.entry_name = "手机互传".into();
        tap(&mut app, &f, &i, Action::Type(Cap::Enter));
        assert_eq!(app.state.entry_names.get("file_transfer").map(String::as_str), Some("手机互传"));
        // 恢复默认把名字也清掉。
        tap(&mut app, &f, &i, Action::HomeReset);
        assert!(app.state.entry_names.is_empty(), "restoring the defaults clears the names too");
    }

    #[test]
    fn the_others_section_moves_but_is_never_removed() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::HomeOrder, W, H, PPD);
        // 两栏：才有东西可越过。
        app.state.home_sections = vec![
            crate::app::Section { name: "甲".into(), entries: vec![Entry::Files], icon: crate::icons::Icon::Layers, icon_color: None, collapsed: false },
            crate::app::Section { name: "乙".into(), entries: vec![Entry::Modules], icon: crate::icons::Icon::Layers, icon_color: None, collapsed: false },
        ];
        app.state.home_rest.retain(|entry| !matches!(entry, Entry::Files | Entry::Modules));
        let n = app.state.home_sections.len();
        assert_eq!(n, 2);
        assert_eq!(app.state.home_rest_at, None, "默认在末尾");
        tap(&mut app, &f, &i, Action::HomeShiftRest { up: true });
        assert_eq!(app.state.home_rest_at, Some(n - 1), "上移一格");
        for _ in 0..n {
            tap(&mut app, &f, &i, Action::HomeShiftRest { up: true });
        }
        assert_eq!(app.state.home_rest_at, Some(0), "挪到最前就停住");
        for _ in 0..n + 1 {
            tap(&mut app, &f, &i, Action::HomeShiftRest { up: false });
        }
        assert_eq!(app.state.home_rest_at, None, "再往下就回到末尾");
        // 排序页上有它的改名与上下移，删除钮只属于分组。
        let acts: Vec<Action> = app.frame(&f, &i).hits.iter().map(|h| h.action).collect();
        assert!(acts.contains(&Action::HomeShiftRest { up: true }), "有上移");
        assert!(acts.contains(&Action::HomeShiftRest { up: false }), "有下移");
        assert!(acts.contains(&Action::HomeRenameRest), "有改名");
        let deletes = acts.iter().filter(|a| matches!(a, Action::HomeDeleteSection(_))).count();
        assert_eq!(deletes, n, "删除钮只有分组才有，兜底的那一栏没有");
        // 位置留在设置里。
        app.state.home_rest_at = Some(1);
        assert_eq!(crate::settings::Settings::of(&app.state).home_rest_at, Some(1));
        // 删掉排在它前面的那一栏，它的位置跟着往前一格。
        tap(&mut app, &f, &i, Action::HomeDeleteSection(0));
        assert_eq!(app.state.home_rest_at, Some(0), "删掉排在前面的那一栏，它的位置跟着往前一格");
    }

    #[test]
    fn removing_a_section_hands_its_entries_back_to_the_others() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::HomeOrder, W, H, PPD);
        app.state.home_sections = vec![crate::app::Section {
            name: "甲".into(),
            entries: vec![Entry::Files, Entry::Modules],
            icon: crate::icons::Icon::Layers,
            icon_color: None,
            collapsed: false,
        }];
        app.state.home_rest.retain(|entry| !matches!(entry, Entry::Files | Entry::Modules));
        let before = app.state.home_rest.len();
        tap(&mut app, &f, &i, Action::HomeDeleteSection(0));
        assert!(app.state.home_sections.is_empty(), "the section is gone");
        assert_eq!(
            &app.state.home_rest[before..],
            &[Entry::Files, Entry::Modules],
            "the entries it held land at the end of Others, in the order they had"
        );
        // 每一条都还在，一个也没丢：分组里的、置顶里的、「其他」里的加起来正好是全部。
        let mut all: Vec<Entry> = app.state.home_rest.clone();
        all.extend(app.state.home_top.iter().copied());
        for section in &app.state.home_sections {
            all.extend(section.entries.iter().copied());
        }
        for entry in crate::app::home::default_rest() {
            assert!(all.contains(&entry), "{entry:?} is nowhere");
        }
    }

    #[test]
    fn the_home_title_can_be_the_owners_own() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Home, W, H, PPD);
        assert_eq!(app.home_title(), crate::pages::HOME_TITLE, "默认还是 Skyward");
        assert_eq!(app.frame(&f, &i).title, crate::pages::HOME_TITLE);
        // 起个名字，首页顶上那个大字就换成它；设置里也留住。
        app.state.home_title = "槑的小天地".into();
        app.refresh();
        assert_eq!(app.home_title(), "槑的小天地");
        assert_eq!(app.frame(&f, &i).title, "槑的小天地");
        assert_eq!(crate::settings::Settings::of(&app.state).home_title, "槑的小天地");
        // 空着就是回 Skyward。
        app.state.home_title.clear();
        assert_eq!(app.home_title(), crate::pages::HOME_TITLE);
        // 入口在排序页，和「新建分组」「恢复默认」并排。
        let mut order = App::new(Screen::HomeOrder, W, H, PPD);
        let acts: Vec<Action> = order.frame(&f, &i).hits.iter().map(|h| h.action).collect();
        assert!(acts.contains(&Action::EditHomeTitle), "排序页上有「首页标题」");
        // 恢复默认把它一起清掉。
        order.state.home_title = "槑".into();
        tap(&mut order, &f, &i, Action::HomeReset);
        assert!(order.state.home_title.is_empty(), "恢复默认连首页标题一起清");
    }

    /// 首页每一条都点得开、开出来那页画得出来：漏配页面或漏配输入框会在这里红
    /// （0.0.163 的闪退就是这样漏掉的）。2026-11-27。
    #[test]
    fn every_home_entry_opens_a_page_that_draws() {
        let (f, i) = (fonts(), info());
        for entry in crate::app::default_rest() {
            let mut app = App::new(Screen::Home, W, H, PPD);
            if !app.state.offers(entry.screen()) {
                // 这台手机没有的入口（WLAN、第二系统、版本更新）首页不摆，也就点不到。
                continue;
            }
            let action = entry.action();
            tap(&mut app, &f, &i, action);
            if matches!(action, Action::FilesOtg) {
                // 「U 盘管理」没插盘就不换页：只要求点得动。
                continue;
            }
            let expected = match action {
                Action::Open(screen) => screen,
                _ => entry.screen(),
            };
            assert_eq!(app.screen(), expected, "{entry:?} 打开它自己那页");
            let frame = app.frame(&f, &i);
            assert!(frame.canvas.h > 0, "{entry:?} 那页画得出来");
        }
    }

    #[test]
    fn a_renamed_feature_is_found_by_its_own_name() {
        let mut names = std::collections::BTreeMap::new();
        names.insert("files".to_string(), "我的文件".to_string());
        let found = crate::search::find("我的文件", crate::lang::Lang::Hans, &names);
        assert_eq!(found.first().map(|entry| entry.screen), Some(Screen::Files), "搜新名字找得到");
        assert_eq!(crate::search::home_name(Screen::Files, &names), Some("我的文件"), "列出来也用新名字");
        assert_eq!(crate::search::home_name(Screen::Files, &Default::default()), None, "没改过就没有");
        // 老名字照旧搜得到。
        assert!(!crate::search::find("文件管理", crate::lang::Lang::Hans, &names).is_empty());
    }

    /// 布局的导出与导入都能自己挑位置（2026-11-27）。
    #[test]
    fn the_layout_pages_can_be_given_a_place() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Layout, W, H, PPD);
        // 导出：从内部存储开始挑，这一层就能写。
        tap(&mut app, &f, &i, Action::LayoutBrowseExport);
        assert_eq!(app.screen(), Screen::LayoutBrowse);
        assert!(app.state.layout_exporting, "这是在挑导出的目录");
        assert_eq!(app.state.layout_dir.path, "/sdcard");
        assert_eq!(
            tap(&mut app, &f, &i, Action::LayoutExportHere),
            vec![Effect::ExportLayoutTo { path: "/sdcard".into() }],
            "就在这一层写"
        );
        // 导入：从布局文件夹开始挑，列的是 .json（先退回布局备份那一页）。
        tap_back(&mut app, &f, &i, 0);
        assert_eq!(app.screen(), Screen::Layout);
        tap(&mut app, &f, &i, Action::LayoutBrowseImport);
        assert_eq!(app.screen(), Screen::LayoutBrowse);
        assert!(!app.state.layout_exporting, "这是在挑要导入的文件");
        assert_eq!(app.state.layout_dir.path, "/sdcard/Skyward");
        // 根上的「上一层」不动。
        app.state.layout_dir = crate::app::Folder::new("/");
        assert!(app.act(Action::LayoutUp, 0).is_empty(), "根上没有上一层");
    }

    #[test]
    fn theme_previews_switch_the_theme() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Settings, W, H, PPD);
        tap(&mut app, &f, &i, Action::Theme(1));
        assert_eq!(app.state.theme, 1);
        assert!(app.state.dark);
        assert!(app.theme().dark);
        tap(&mut app, &f, &i, Action::Theme(2));
        assert_eq!(app.state.theme, 2);
        assert!(!app.state.dark, "柔光也是亮底");
        assert!(!app.theme().dark);
        assert_eq!(app.theme().id(), 2, "柔光有自己的调色板");
        tap(&mut app, &f, &i, Action::Theme(3));
        assert_eq!(app.state.theme, 3);
        assert!(app.state.dark, "暗光是暗底");
        assert!(app.theme().dark);
        assert_eq!(app.theme().id(), 3, "暗光是第四套调色板");
        assert_eq!(crate::settings::Settings::of(&app.state).dark, true, "暗光写进文件也是暗底");
        tap(&mut app, &f, &i, Action::Theme(0));
        assert_eq!(app.state.theme, 0);
        assert!(!app.state.dark);
        // 点一个主题就是「用这一套配色」：自定义的主色与背景色都清掉。
        app.state.accent = Some((10, 200, 90));
        app.state.background = Some((20, 20, 30));
        // 设置文件里存的是主题号；老文件没有这个键，按 dark 推。
        assert_eq!(crate::settings::Settings::of(&app.state).theme, Some(0));
        // 点一个主题就是「用这一套配色」：自定义的主色与背景色都清掉。
        app.state.accent = Some((10, 200, 90));
        app.state.background = Some((20, 20, 30));
        tap(&mut app, &f, &i, Action::Theme(2));
        assert_eq!(app.state.theme, 2);
        assert_eq!(app.state.accent, None, "点主题后回到它自带的主色");
        assert_eq!(app.state.background, None, "背景色也回到它自带的");
        let old = crate::settings::Settings::read("{\"dark\": true}").expect("reads");
        assert_eq!(old.theme, None);
        let mut back = App::new(Screen::Settings, W, H, PPD);
        old.apply(&mut back.state);
        assert_eq!(back.state.theme, 1, "老设置文件的 dark=true 就是暗主题");
    }

    #[test]
    fn the_owner_can_pick_an_accent_colour() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Accent, W, H, PPD);
        // 三组颜色卡默认是收起的，这些用例要拨滑杆，先全展开（2026-11-28）。
        app.state.palette_open = [true; 4];
        app.refresh();
        let default = app.theme().pal.accent;
        assert_eq!(app.state.accent, None, "没起就用主题自带的");
        // 拨红那一根。
        let track = app.frame(&f, &i).hits.iter().find(|h| h.action == Action::Slider(Slider::AccentRed)).unwrap().rect;
        let x = track.x + track.w * 0.8;
        let y = track.centre().1 - app.top().1;
        app.touch(Touch::Down(x, y), &f, 0);
        app.touch(Touch::Up, &f, 0);
        let (r, g, b) = app.state.accent.expect("拨过就有了自己的颜色");
        assert!(r > 180, "红拨到八成：{r}");
        assert_eq!(app.theme().pal.accent, crate::color::Rgba::rgb(r, g, b));
        assert_ne!(app.theme().pal.accent, default, "确实换了主色");
        // 设置文件里留得住，恢复默认就清掉。
        let kept = crate::settings::Settings::of(&app.state);
        assert_eq!(kept.accent, Some([r, g, b]));
        tap(&mut app, &f, &i, Action::AccentReset);
        assert_eq!(app.state.accent, None);
        assert_eq!(app.theme().pal.accent, default);
    }

    #[test]
    fn a_section_icon_can_have_its_own_colour() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Home, W, H, PPD);
        app.state.home_sections.push(crate::app::Section {
            name: "甲".into(),
            entries: vec![Entry::Files],
            icon: crate::icons::Icon::Layers,
            icon_color: Some((226, 92, 78)),
            collapsed: false,
        });
        let kept = crate::settings::Settings::of(&app.state);
        assert_eq!(kept.home_sections[0].icon_color, Some([226, 92, 78]), "颜色写进设置");
        // 布局备份也要带上。
        let layout = crate::layout::Layout::of(&app.state);
        assert_eq!(layout.home_sections[0].icon_color, Some([226, 92, 78]));
        let text = layout.to_json();
        let mut back = State::default();
        crate::layout::Layout::from_json(&text).expect("reads").apply(&mut back);
        assert_eq!(back.home_sections[0].icon_color, Some((226, 92, 78)), "导出再导入还在");
        // 图标页有颜色命中，点一个就改。
        let mut pick = App::new(Screen::HomeIcon, W, H, PPD);
        pick.act(Action::HomePickIconColor(Some((60, 178, 128))), 0);
        assert_eq!(pick.state.section_icon_color, Some((60, 178, 128)));
    }

    #[test]
    fn the_background_can_be_the_owners_own_and_the_ink_follows_it() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Accent, W, H, PPD);
        // 三组颜色卡默认是收起的，这些用例要拨滑杆，先全展开（2026-11-28）。
        app.state.palette_open = [true; 4];
        app.refresh();
        let was = app.theme().pal.bg;
        assert_eq!(app.state.background, None, "没起就用主题自带的");
        // 三个分量都拨到很低，才是真正的深底。
        for which in [Slider::BackRed, Slider::BackGreen, Slider::BackBlue] {
            let track = app.frame(&f, &i).hits.iter().find(|h| h.action == Action::Slider(which)).unwrap().rect;
            let x = track.x + track.w * 0.04;
            let y = track.centre().1 - app.top().1;
            app.touch(Touch::Down(x, y), &f, 0);
            app.touch(Touch::Up, &f, 0);
        }
        let bg = app.state.background.expect("拨过就有了自己的背景");
        assert_ne!(app.theme().pal.bg, was, "底色换了");
        assert_eq!((app.theme().pal.bg.r, app.theme().pal.bg.g, app.theme().pal.bg.b), bg);
        // 底色深了，字要浅：否则看不见。
        let ink = app.theme().pal.text;
        let light = u32::from(ink.r) + u32::from(ink.g) + u32::from(ink.b);
        assert!(light > 600, "深底上用的是浅字：{light}");
        // 设置文件留得住，恢复默认清掉。
        assert_eq!(crate::settings::Settings::of(&app.state).background, Some([bg.0, bg.1, bg.2]));
        tap(&mut app, &f, &i, Action::BackgroundReset);
        assert_eq!(app.state.background, None);
        assert_eq!(app.theme().pal.bg, was);
    }

    /// 浅色的强调色下，压在它上面的图标、开关旋钮、滑杆旋钮都要换深色，
    /// 否则白压白什么都看不见（2026-11-28）。
    #[test]
    fn a_pale_accent_gets_dark_marks_on_it() {
        let mut state = State::default();
        state.accent = Some((245, 222, 60)); // 亮黄
        let app = App { state, ..App::new(Screen::Home, W, H, PPD) };
        let t = app.theme();
        let ink = crate::color::ink_on(t.pal.accent);
        let dark = u32::from(ink.r) + u32::from(ink.g) + u32::from(ink.b) < 200;
        assert!(dark, "亮黄上用的是深色墨");
        // 深色强调色则相反。
        let mut state = State::default();
        state.accent = Some((30, 40, 120));
        let app = App { state, ..App::new(Screen::Home, W, H, PPD) };
        let ink = crate::color::ink_on(app.theme().pal.accent);
        let light = u32::from(ink.r) + u32::from(ink.g) + u32::from(ink.b) > 600;
        assert!(light, "深蓝上用的是浅色墨");
    }

    /// 手指按在滑杆上时，主循环必须每帧重画；否则要等下一个触摸事件，
    /// 滑杆看着就是「跟一下、停一下」（2026-11-28 真机反馈）。
    #[test]
    fn a_finger_on_a_slider_asks_for_a_frame_every_time() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Accent, W, H, PPD);
        // 三组颜色卡默认是收起的，这些用例要拨滑杆，先全展开（2026-11-28）。
        app.state.palette_open = [true; 4];
        app.refresh();
        let track = app.frame(&f, &i).hits.iter().find(|h| h.action == Action::Slider(Slider::AccentRed)).unwrap().rect;
        let y = track.centre().1 - app.top().1;
        app.touch(Touch::Down(track.x + track.w * 0.3, y), &f, 1000);
        assert_eq!(app.deadline(1000), Some(0), "按住滑杆时立刻要下一帧");
        app.touch(Touch::Move(track.x + track.w * 0.6, y), &f, 1016);
        assert_eq!(app.deadline(1016), Some(0), "拖动中同样每帧都要");
        app.touch(Touch::Up, &f, 1032);
        assert_ne!(app.deadline(1032), Some(0), "松手后不再逼着每帧画");
    }

    /// 拖颜色滑杆必须把缓存帧丢掉：只标 dirty 的话 `compose` 会复用旧帧，
    /// 画面根本不更新（2026-11-28 真机：颜色滑杆看着不跟手）。
    #[test]
    fn a_colour_slider_throws_the_cached_frame_away() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Accent, W, H, PPD);
        // 三组颜色卡默认是收起的，这些用例要拨滑杆，先全展开（2026-11-28）。
        app.state.palette_open = [true; 4];
        app.refresh();
        app.frame(&f, &i); // 先把帧画出来、缓存住
        let track = app.frame(&f, &i).hits.iter().find(|h| h.action == Action::Slider(Slider::BackRed)).unwrap().rect;
        let y = track.centre().1 - app.top().1;
        let before = app.theme().pal.bg;
        app.touch(Touch::Down(track.x + track.w * 0.1, y), &f, 1000);
        app.touch(Touch::Up, &f, 1016);
        assert_ne!(app.theme().pal.bg, before, "底色变了");
        // 再取一帧：必须按新颜色重画，不能还是旧的那张。
        let after = app.frame(&f, &i);
        assert!(after.canvas.h > 0);
        assert_eq!(
            (app.theme().pal.bg.r, app.theme().pal.bg.g, app.theme().pal.bg.b),
            app.state.background.expect("拨过就有自己的背景"),
            "主题跟着新底色走"
        );
    }

    #[test]
    fn dragging_the_track_sets_brightness() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Settings, W, H, PPD);
        let track = app.frame(&f, &i).hits.iter().find(|h| h.action == Action::Slider(Slider::Brightness)).unwrap().rect;
        let y = track.centre().1 - app.top().1;
        assert!(app.touch(Touch::Down(track.x + track.w * 0.25, y), &f, 0).is_empty());
        assert_eq!(app.panel(0), Some(0.25));
        assert!(app.touch(Touch::Move(track.x + track.w * 0.75, y + 40.0), &f, 0).is_empty());
        assert_eq!(app.panel(0), Some(0.75));
        assert!(app.touch(Touch::Up, &f, 0).is_empty(), "the panel shows the brightness");
        assert_eq!(app.state.brightness, 0.75);
    }

    #[test]
    fn the_strength_slider_taps_the_motor_as_strongly_as_it_is_let_go() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Settings, W, H, PPD);
        let track = app.frame(&f, &i).hits.iter().find(|h| h.action == Action::Slider(Slider::Vibration)).unwrap().rect;
        let y = track.centre().1 - app.top().1;
        assert!(app.touch(Touch::Down(track.x + track.w * 0.25, y), &f, 0).is_empty());
        assert!(app.touch(Touch::Move(track.x + track.w * 0.8, y + 40.0), &f, 0).is_empty(), "nothing taps while the finger moves");
        assert_eq!(app.touch(Touch::Up, &f, 0), vec![Effect::Haptic], "let go, the motor taps");
        assert!((app.state.vibration - 0.8).abs() < 1e-5);
        assert!(app.touch(Touch::Down(track.x - 50.0, y), &f, 0).is_empty());
        assert!(app.touch(Touch::Up, &f, 0).is_empty(), "touched beside the track, the slider stays");
        app.state.vibrate = false;
        app.touch(Touch::Down(track.x, y), &f, 0);
        assert!(app.touch(Touch::Up, &f, 0).is_empty(), "with touch vibration off, the motor stays still");
        assert_eq!(app.state.vibration, 0.0, "the strength still moves, down to the slider's left end");
    }

    #[test]
    fn the_language_chosen_is_spoken_on_every_page() {
        let (f, i) = (fonts(), info());
        let mut app = opened(Screen::Settings, &f, &i);
        tap(&mut app, &f, &i, Action::Open(Screen::Language));
        assert_eq!(app.frame(&f, &i).title, "语言");
        tap(&mut app, &f, &i, Action::Language(Lang::En));
        assert_eq!((app.state.lang, app.screen()), (Lang::En, Screen::Language), "the page stays");
        assert_eq!(app.frame(&f, &i).title, "Language");
        tap(&mut app, &f, &i, Action::Language(Lang::Hant));
        assert_eq!(app.frame(&f, &i).title, "語言");
        tap_back(&mut app, &f, &i, 0);
        app.tick(1000);
        assert_eq!((app.screen(), app.frame(&f, &i).title.as_ref().to_owned()), (Screen::Settings, "選項設定".to_owned()), "and so does the page gone back to");
        app.set_mounts(Ok(vec![MountRow { base: "odm".into(), point: "/odm".into(), mounted: true, holders: vec!["qseecomd".into()] }]));
        tap(&mut app, &f, &i, Action::Open(Screen::Language));
        tap(&mut app, &f, &i, Action::Language(Lang::En));
        tap_back(&mut app, &f, &i, 0);
        app.tick(2000);
        tap_back(&mut app, &f, &i, 2000);
        app.tick(3000);
        // 分区管理默认搬到了首页「其他」（2026-11-27），从那儿点进去。
        tap(&mut app, &f, &i, Action::Open(Screen::Partitions));
        tap(&mut app, &f, &i, Action::Open(Screen::Mount));
        tap(&mut app, &f, &i, Action::Unavailable("A partition in use can't be unmounted"));
        assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("A partition in use can't be unmounted"), "as do its messages");
    }

    #[test]
    fn a_language_chosen_is_kept_and_spoken_over_the_one_the_system_names() {
        let (f, i) = (fonts(), info());
        let mut app = opened(Screen::Settings, &f, &i);
        app.take_settings(None, Some(Lang::Hant));
        assert_eq!((app.state.lang, app.settings().language), (Lang::Hant, None), "the system's, until one is chosen");
        tap(&mut app, &f, &i, Action::Open(Screen::Language));
        tap(&mut app, &f, &i, Action::Language(Lang::En));
        let kept = app.settings();
        assert_eq!(kept.language.as_deref(), Some("en"));

        let mut next = App::new(Screen::Home, W, H, PPD);
        next.take_settings(Some(&kept), Some(Lang::Hans));
        assert_eq!(next.state.lang, Lang::En, "the next start speaks the language chosen");
        assert_eq!(next.settings(), kept, "and keeps it chosen");
    }

    #[test]
    fn with_no_language_chosen_a_start_speaks_the_system_s_or_else_the_one_last_spoken() {
        let spoke_english = Settings { spoken: Some("en".into()), ..Settings::default() };
        let mut app = App::new(Screen::Home, W, H, PPD);
        app.take_settings(Some(&spoke_english), Some(Lang::Hant));
        assert_eq!(app.state.lang, Lang::Hant, "the one the system names");
        let mut fastboot = App::new(Screen::Fastboot, W, H, PPD);
        fastboot.take_settings(Some(&spoke_english), None);
        assert_eq!(fastboot.state.lang, Lang::En, "a start that names none, as fastboot's");
        let mut first = App::new(Screen::Fastboot, W, H, PPD);
        first.take_settings(None, None);
        assert_eq!(first.state.lang, State::default().lang, "and with nothing kept, the pages' own");
    }

    #[test]
    fn the_other_pages_choices_are_kept_too() {
        let (f, i) = (fonts(), info());
        let mut app = opened(Screen::Settings, &f, &i);
        tap(&mut app, &f, &i, Action::Toggle(Switch::Vibrate));
        app.state.check_signature = true;
        app.state.backup_to = Place::UsbDrive;
        app.state.logs_to = 1;
        let kept = app.settings();
        let mut next = App::new(Screen::Home, W, H, PPD);
        next.take_settings(Some(&kept), None);
        assert!(!next.state.vibrate && next.state.check_signature);
        assert_eq!((next.state.backup_to, next.state.logs_to), (Place::UsbDrive, 1));
    }

    #[test]
    fn logs_are_exported_as_ticked_where_they_can_go() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Logs, W, H, PPD);
        let both = Effect::ExportLogs { recovery: true, kernel: true, storage: false };
        assert_eq!(tap(&mut app, &f, &i, Action::ExportLogs), vec![both], "both, to the temporary folder, at first");
        tap(&mut app, &f, &i, Action::LogPart(0));
        tap(&mut app, &f, &i, Action::LogsTo(1));
        assert!(tap(&mut app, &f, &i, Action::ExportLogs).is_empty(), "internal storage waits for the data partition");
        app.tick(1000);
        assert_eq!(app.deadline(1000), Some(TOAST_MS), "and says so");
        app.data_waiting(None);
        assert_eq!(tap(&mut app, &f, &i, Action::ExportLogs), vec![Effect::ExportLogs { recovery: false, kernel: true, storage: true }]);
        tap(&mut app, &f, &i, Action::LogPart(1));
        assert!(tap(&mut app, &f, &i, Action::ExportLogs).is_empty(), "nothing ticked, nothing saved");
    }

    /// Where a zone is in [`TIME_ZONES`], by its name in the tz database.
    fn zone(tz: &str) -> usize {
        listed(tz).expect("a zone listed")
    }

    /// 2026-01-15 12:00 UTC, and 2026-07-01 12:00 UTC.
    const WINTER: i64 = 1_768_478_400;
    const SUMMER: i64 = 1_782_907_200;

    /// Whether the page shown has a control that does `action`.
    fn offers(app: &mut App, f: &Fonts, i: &DeviceInfo, action: Action) -> bool {
        app.frame(f, i).hits.iter().any(|h| h.action == action)
    }

    #[test]
    fn a_time_zone_chosen_from_its_part_of_the_world_is_the_one_kept() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Settings, W, H, PPD);
        app.set_now(WINTER);
        tap(&mut app, &f, &i, Action::Open(Screen::TimeZone));
        assert_eq!(app.state.zone().iana_name(), Some("Asia/Shanghai"), "China until another is chosen");
        assert!(!offers(&mut app, &f, &i, Action::Toggle(Switch::SystemTimeZone)), "a phone with no system has no zone of its own to follow");
        tap(&mut app, &f, &i, Action::Open(Screen::TimeZones(Region::EuropeAfrica)));
        tap(&mut app, &f, &i, Action::TimeZone(zone("Europe/London")));
        assert_eq!(app.screen(), Screen::TimeZones(Region::EuropeAfrica), "the page stays");
        assert_eq!(fmt::clock(WINTER, app.state.zone()), "12:00");
        tap_back(&mut app, &f, &i, 1000);
        tap_at(&mut app, &f, &i, Action::TimeZone(zone(UTC)), 2000);
        assert_eq!(app.state.zone_name(), "协调世界时");
    }

    #[test]
    fn the_system_s_time_zone_is_followed_until_another_is_chosen() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::TimeZone, W, H, PPD);
        app.set_now(SUMMER);
        app.set_system_zone("Europe/Rome").unwrap();
        assert_eq!(app.state.zone_listed(), Some(zone("Europe/Berlin")), "Rome keeps Central European Time");
        assert_eq!(app.state.zone_name(), "中欧时间");
        assert_eq!(fmt::clock(SUMMER, app.state.zone()), "14:00");
        // Turned off, the switch leaves the clock in the zone it kept.
        tap(&mut app, &f, &i, Action::Toggle(Switch::SystemTimeZone));
        assert!(!app.state.follow_system_zone);
        assert_eq!(app.state.zone().iana_name(), Some("Europe/Berlin"));
        assert_eq!(fmt::clock(SUMMER, app.state.zone()), "14:00");
        tap_at(&mut app, &f, &i, Action::TimeZone(zone(UTC)), 1000);
        assert_eq!(fmt::clock(SUMMER, app.state.zone()), "12:00");
        tap_at(&mut app, &f, &i, Action::Toggle(Switch::SystemTimeZone), 2000);
        assert!(app.state.follow_system_zone);
        assert_eq!(fmt::clock(SUMMER, app.state.zone()), "14:00", "Rome's again");
        tap_at(&mut app, &f, &i, Action::TimeZone(zone(UTC)), 3000);
        assert!(!app.state.follow_system_zone, "a zone chosen is kept in place of the system's");
    }

    #[test]
    fn a_zone_of_the_system_s_that_is_not_listed_is_kept_under_its_own_name() {
        let mut app = App::new(Screen::TimeZone, W, H, PPD);
        app.set_system_zone("Asia/Kabul").unwrap();
        assert_eq!((app.state.zone_listed(), app.state.zone_name()), (None, "Asia/Kabul"));
        assert_eq!(fmt::utc_offset(SUMMER, app.state.zone()), "UTC+04:30");
        assert!(app.set_system_zone("Mars/Olympus").is_err(), "a name the recovery carries no rules for");
        assert_eq!(app.state.zone_name(), "Asia/Kabul", "the zone kept stays");
        app.state.follow_system_zone = false;
        assert_eq!(app.state.zone_name(), "中国标准时间");
    }

    #[test]
    fn a_part_of_the_world_lists_its_zones_by_how_far_they_are_from_utc_now() {
        let (f, i) = (fonts(), info());
        for now in [WINTER, SUMMER] {
            for region in Region::ALL {
                let mut app = App::new(Screen::TimeZones(region), W, H, PPD);
                app.set_now(now);
                let zones: Vec<usize> = app.frame(&f, &i).hits.iter().map(|h| match h.action {
                    Action::TimeZone(at) => at,
                    other => panic!("{region:?} lists only zones, not {other:?}"),
                }).collect();
                let of_region = TIME_ZONES.iter().filter(|zone| zone.region == Some(region)).count();
                assert_eq!(zones.len(), of_region, "{region:?} lists each of its zones");
                let offsets: Vec<i32> = zones.iter().map(|&at| fmt::utc_offset_seconds(now, fmt::rules(at))).collect();
                assert!(offsets.is_sorted(), "{region:?} at {now}: {offsets:?}");
            }
        }
    }

    #[test]
    fn the_time_zone_pages_are_drawn_again_when_a_zone_s_clocks_change() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::TimeZones(Region::EuropeAfrica), W, H, PPD);
        // 2026-03-29 00:59 UTC, a minute before Europe's clocks go forward.
        let before = 1_774_745_940;
        app.set_now(before);
        app.frame(&f, &i);
        app.set_now(before + 30);
        assert!(app.frame.is_some(), "the same minute");
        app.set_now(before + 60);
        assert!(app.frame.is_none(), "London is an hour ahead of UTC now");
        app.frame(&f, &i);
        app.set_now(before + 120);
        assert!(app.frame.is_some(), "no zone's clocks changed in this minute");
    }

    #[test]
    fn choosing_how_long_the_screen_stays_on() {
        let (f, i) = (fonts(), info());
        let mut app = opened(Screen::Settings, &f, &i);
        tap(&mut app, &f, &i, Action::Open(Screen::ScreenOff));
        assert_eq!(app.screen(), Screen::ScreenOff);
        let frame = app.frame(&f, &i);
        assert_eq!(frame.title, "息屏时间");
        assert!(frame.back);
        // The choices sit in order, top to bottom.
        let actions: Vec<Action> = frame.hits.iter().map(|h| h.action).collect();
        assert_eq!(actions, (0..SCREEN_OFF.len()).map(Action::ScreenOff).collect::<Vec<_>>());
        tap(&mut app, &f, &i, Action::ScreenOff(0));
        assert_eq!(app.state.screen_off, 0);
        assert_eq!(app.screen(), Screen::ScreenOff, "the page stays");
        // Fifteen seconds, dim for the last three, once the row tapped has
        // faded back.
        app.tick(1000);
        assert_eq!(app.deadline(1000), Some(12_000));
        app.tick(15_000);
        assert!(!app.display_on());
    }
}
