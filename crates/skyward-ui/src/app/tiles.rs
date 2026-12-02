//! 控制中心摆的磁贴：有哪几种、各叫什么、按什么顺序摆。
//!
//! 摆法存在 `/metadata/skyward/tiles` 里，一行一个磁贴的名字；没存过时
//! 按 [`DEFAULT`] 摆。名字是给文件用的，改一个字就对不上旧文件。

use super::*;

/// 控制中心可以摆的一种磁贴。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tile {
    // 头十二个是默认摆法：一行四个、三排。后加的在「添加磁贴」里等着。
    Wlan,
    Vibrate,
    FileTransfer,
    Usb,
    Files,
    Modules,
    Terminal,
    Screenshot,
    Reboot,
    Settings,
    Backup,
    Restore,
    // 后加的：备份、恢复这些原来只在页面里点得到的东西。
    Mount,
    Filesystems,
    Logs,
    Systems,
    ScreenOff,
    /// 充电设置：充电器在给多少功率，以及充电档位与温控。
    Charge,
    /// 解密数据：打开数据分区。
    Decrypt,
    Update,
    SkywardUpdate,
    Relabel,
    /// 录屏：开始、暂停、停下这一段，以及录成什么样。
    Record,
    /// Root 管理：KernelSU 与 Magisk。
    Root,
    /// vbmeta：查看、备份并写回槽位的 vbmeta。
    Avb,
}

/// 没存过时摆的：原来那十二枚，一行四个、三排。
pub const DEFAULT: [Tile; 12] = [
    Tile::Wlan,
    Tile::Vibrate,
    Tile::FileTransfer,
    Tile::Usb,
    Tile::Files,
    Tile::Modules,
    Tile::Terminal,
    Tile::Screenshot,
    Tile::Reboot,
    Tile::Settings,
    Tile::Backup,
    Tile::Restore,
];

/// 全部磁贴，按默认摆的顺序排：前十二个是 [`DEFAULT`]，后面是后加的。
pub const TILES: [Tile; 25] = [
    Tile::Wlan,
    Tile::Vibrate,
    Tile::FileTransfer,
    Tile::Usb,
    Tile::Files,
    Tile::Modules,
    Tile::Terminal,
    Tile::Screenshot,
    Tile::Reboot,
    Tile::Settings,
    Tile::Backup,
    Tile::Restore,
    Tile::Mount,
    Tile::Filesystems,
    Tile::Logs,
    Tile::Systems,
    Tile::ScreenOff,
    Tile::Charge,
    Tile::Decrypt,
    Tile::Update,
    Tile::SkywardUpdate,
    Tile::Relabel,
    Tile::Record,
    Tile::Root,
    Tile::Avb,
];

impl Tile {
    /// 存进文件的名字：认得出是哪一个就行。
    pub fn id(self) -> &'static str {
        match self {
            Tile::Wlan => "wlan",
            Tile::Vibrate => "vibrate",
            Tile::FileTransfer => "mtp",
            Tile::Usb => "usb",
            Tile::Files => "files",
            Tile::Modules => "modules",
            Tile::Terminal => "terminal",
            Tile::Screenshot => "screenshot",
            Tile::Reboot => "reboot",
            Tile::Settings => "settings",
            Tile::Backup => "backup",
            Tile::Restore => "restore",
            Tile::Mount => "mount",
            Tile::Filesystems => "filesystems",
            Tile::Logs => "logs",
            Tile::Systems => "systems",
            Tile::ScreenOff => "screenoff",
            Tile::Charge => "charge",
            Tile::Decrypt => "decrypt",
            Tile::Update => "update",
            Tile::SkywardUpdate => "skywardupdate",
            Tile::Relabel => "relabel",
            Tile::Record => "record",
            Tile::Root => "root",
            Tile::Avb => "avb",
        }
    }

    /// 文件里这个名字说的是哪一个；不是磁贴就是 `None`。
    pub fn from_id(id: &str) -> Option<Tile> {
        TILES.into_iter().find(|t| t.id() == id.trim())
    }

    /// 磁贴下面那行字。WLAN 的开关状态在画的时候另说。
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Tile::Wlan => "WLAN",
            Tile::Vibrate => l.among("震动", "震動", "Haptics"),
            Tile::FileTransfer => "MTP",
            Tile::Usb => l.among("U 盘", "USB 隨身碟", "USB drive"),
            Tile::Files => l.among("文件管理", "檔案管理", "Files"),
            Tile::Modules => l.among("模块管理", "模組管理", "Modules"),
            Tile::Terminal => l.among("模拟终端", "模擬終端", "Terminal emulator"),
            Tile::Screenshot => l.among("截图", "截圖", "Screenshot"),
            Tile::Reboot => l.among("重启", "重新啟動", "Reboot"),
            Tile::Settings => l.among("设置", "設定", "Settings"),
            Tile::Backup => l.among("备份", "備份", "Backup"),
            Tile::Restore => l.among("恢复", "還原", "Restore"),
            Tile::Mount => l.among("挂载", "掛載", "Mount"),
            Tile::Filesystems => l.among("文件系统", "檔案系統", "Filesystems"),
            Tile::Logs => l.among("日志", "日誌", "Logs"),
            Tile::Systems => l.among("第二系统", "第二系統", "Dual boot"),
            Tile::ScreenOff => l.among("息屏时间", "螢幕逾時", "Screen timeout"),
            Tile::Charge => l.among("充电设置", "充電設定", "Charge settings"),
            Tile::Decrypt => l.among("解密数据", "解密資料", "Decrypt"),
            Tile::Update => l.among("系统更新", "系統更新", "System update"),
            Tile::SkywardUpdate => l.among("版本更新", "版本更新", "Version update"),
            Tile::Relabel => l.among("文件标签", "檔案標籤", "Relabel"),
            Tile::Record => l.among("录屏", "錄影", "Record"),
            Tile::Root => l.among("Root 管理", "Root 管理", "Root"),
            Tile::Avb => l.among("AVB 校验", "AVB 驗證", "AVB verification"),
        }
    }

    /// 它在默认顺序里的位置：「可添加」那段按这个排，删了又加也回到原处。
    pub fn rank(self) -> usize {
        TILES.iter().position(|&t| t == self).unwrap_or(TILES.len())
    }

    /// 磁贴的图标，和它在控制中心上画的是同一个。
    pub fn icon(self) -> crate::icons::Icon {
        use crate::icons::Icon;
        match self {
            Tile::Wlan => Icon::Wlan,
            Tile::Vibrate => Icon::Phone,
            Tile::FileTransfer => Icon::Usb,
            Tile::Usb => Icon::UsbDrive,
            Tile::Files => Icon::Folder,
            Tile::Modules => Icon::Layers,
            Tile::Terminal => Icon::Terminal,
            Tile::Screenshot => Icon::More,
            Tile::Reboot => Icon::Power,
            Tile::Settings => Icon::Gear,
            Tile::Backup => Icon::Backup,
            Tile::Restore => Icon::Restore,
            Tile::Mount => Icon::Mount,
            Tile::Filesystems => Icon::Layers,
            Tile::Logs => Icon::Log,
            Tile::Systems => Icon::Systems,
            Tile::ScreenOff => Icon::Clock,
            Tile::Charge => Icon::Battery,
            Tile::Decrypt => Icon::Lock,
            Tile::Update => Icon::Restore,
            Tile::SkywardUpdate => Icon::Install,
            Tile::Relabel => Icon::Layers,
            Tile::Record => Icon::Record,
            Tile::Root => Icon::Shield,
            Tile::Avb => Icon::Shield,
        }
    }

    /// 这一枚一按打开哪一页；开关和截图自己另有做法，是 `None`。
    pub fn screen(self) -> Option<Screen> {
        match self {
            Tile::Wlan | Tile::Vibrate | Tile::FileTransfer | Tile::Usb | Tile::Screenshot => None,
            Tile::Files => Some(Screen::Files),
            Tile::Modules => Some(Screen::Modules),
            Tile::Terminal => Some(Screen::Terminal),
            Tile::Reboot => Some(Screen::Reboot),
            Tile::Settings => Some(Screen::Settings),
            Tile::Backup => Some(Screen::Backup),
            Tile::Restore => Some(Screen::Restore),
            Tile::Mount => Some(Screen::Mount),
            Tile::Filesystems => Some(Screen::Filesystems),
            Tile::Logs => Some(Screen::Logs),
            Tile::Systems => Some(Screen::Systems),
            Tile::ScreenOff => Some(Screen::ScreenOff),
            Tile::Charge => Some(Screen::Charge),
            Tile::Decrypt => Some(Screen::Decrypt),
            Tile::Update => Some(Screen::Update),
            Tile::SkywardUpdate => Some(Screen::SkywardUpdate),
            Tile::Relabel => Some(Screen::Relabel),
            Tile::Record => Some(Screen::Record),
            Tile::Root => Some(Screen::Root),
            Tile::Avb => Some(Screen::Avb),
        }
    }

    /// 磁贴开着没有：开着的那枚染上主色。开关型的三枚说实话，其余的一按
    /// 就跳页，画成关着的样子。
    pub fn lit(self, s: &State) -> bool {
        match self {
            Tile::Wlan => s.wlan.as_ref().is_some_and(|w| w.power == Power::On),
            Tile::Vibrate => s.vibrate,
            Tile::FileTransfer => s.file_transfer,
            _ => false,
        }
    }
}

/// 把文件里读到的名字读成一串磁贴：认不出的丢掉，重复的只留头一个。
pub fn from_ids<'a>(ids: impl IntoIterator<Item = &'a str>) -> Vec<Tile> {
    let mut out: Vec<Tile> = Vec::new();
    for id in ids {
        if let Some(tile) = Tile::from_id(id)
            && !out.contains(&tile)
        {
            out.push(tile);
        }
    }
    out
}

/// 把一串磁贴写成文件的样子：一行一个名字。
pub fn to_text(tiles: &[Tile]) -> String {
    let mut out = String::new();
    for tile in tiles {
        out.push_str(tile.id());
        out.push('\n');
    }
    out
}

impl State {
    /// 还没摆上去的磁贴，按默认顺序。
    pub fn tiles_left(&self) -> Vec<Tile> {
        let mut left: Vec<Tile> = TILES.into_iter().filter(|t| !self.tiles.contains(t)).collect();
        left.sort_by_key(|t| t.rank());
        left
    }

    /// 把磁贴 `tile` 从控制中心拿下来；本来就没摆就不动。
    pub fn tile_remove(&mut self, tile: Tile) -> bool {
        match self.tiles.iter().position(|&t| t == tile) {
            Some(at) => {
                self.tiles.remove(at);
                true
            }
            None => false,
        }
    }

    /// 把磁贴 `tile` 摆到最后一格；已经摆着就不动。
    pub fn tile_add(&mut self, tile: Tile) -> bool {
        if self.tiles.contains(&tile) {
            return false;
        }
        self.tiles.push(tile);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tile_round_trips_through_its_id() {
        for tile in TILES {
            assert_eq!(Tile::from_id(tile.id()), Some(tile), "{:?}", tile);
        }
        assert_eq!(Tile::from_id(" nope \n"), None);
        // 前后空白是文件写到一半留下的，不算错。
        assert_eq!(Tile::from_id(" wlan\n"), Some(Tile::Wlan));
    }

    #[test]
    fn from_ids_keeps_order_and_drops_repeats_and_strangers() {
        let got = from_ids(["wlan", "bogus", "reboot", "wlan", "wlan"]);
        assert_eq!(got, vec![Tile::Wlan, Tile::Reboot]);
    }

    #[test]
    fn to_text_writes_one_id_a_line() {
        assert_eq!(to_text(&[Tile::Wlan, Tile::Reboot]), "wlan\nreboot\n");
    }

    #[test]
    fn rank_follows_the_default_order() {
        assert!(Tile::Wlan.rank() < Tile::Vibrate.rank());
        assert!(Tile::Avb.rank() + 1 == TILES.len());
    }

    #[test]
    fn the_default_is_the_first_twelve() {
        assert_eq!(DEFAULT.as_slice(), &TILES[..12]);
    }

    #[test]
    fn tiles_can_be_taken_off_and_put_back() {
        let mut s = State::default();
        assert_eq!(s.tiles, DEFAULT.to_vec());
        assert!(s.tile_remove(Tile::Wlan));
        assert!(!s.tile_remove(Tile::Wlan));
        assert!(s.tiles_left().contains(&Tile::Wlan));
        assert!(s.tile_add(Tile::Wlan));
        assert!(!s.tile_add(Tile::Wlan));
        assert!(!s.tiles_left().contains(&Tile::Wlan));
    }
}
