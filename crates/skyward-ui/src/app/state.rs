//! What the pages show and the user changes, all in one place.

use super::*;

/// The least and most the battery's temperature limit may be set to, in
/// whole degrees, and the one a recovery starts with.
pub const THERMAL_LIMIT_LEAST: u8 = 40;
pub const THERMAL_LIMIT_MOST: u8 = 55;
pub const THERMAL_LIMIT_DEFAULT: u8 = 45;

/// How fast the phone is let to charge: which of Xiaomi's own programs the
/// recovery starts, which are decided once as it starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChargeMode {
    /// Neither service runs, so the kernel holds the current at the ceiling
    /// it sets an unchecked battery: the slowest, and the coolest.
    #[default]
    Plain,
    /// Xiaomi's charging service runs, so the kernel is told the battery
    /// passed its check.
    Fast,
    /// The charger's secret keeper runs as well, so the charger may be
    /// verified and go on to the adjustable protocol.
    Fastest,
}

impl ChargeMode {
    /// Each step, in the order the page lists them.
    pub const ALL: [ChargeMode; 3] = [ChargeMode::Plain, ChargeMode::Fast, ChargeMode::Fastest];

    /// What the step is called in the settings file.
    pub fn name(self) -> &'static str {
        match self {
            ChargeMode::Plain => "plain",
            ChargeMode::Fast => "fast",
            ChargeMode::Fastest => "fastest",
        }
    }

    /// The step `name` names, if it names one.
    pub fn named(name: &str) -> Option<ChargeMode> {
        ChargeMode::ALL.into_iter().find(|mode| mode.name() == name)
    }

    /// Whether this step starts Xiaomi's charging service.
    pub fn charging_service(self) -> bool {
        matches!(self, ChargeMode::Fast | ChargeMode::Fastest)
    }

    /// Whether this step starts the charger's secret keeper.
    pub fn secret_keeper(self) -> bool {
        matches!(self, ChargeMode::Fastest)
    }

    /// The step below this one, or none at the plain step.
    pub fn stepped_down(self) -> Option<ChargeMode> {
        match self {
            ChargeMode::Plain => None,
            ChargeMode::Fast => Some(ChargeMode::Plain),
            ChargeMode::Fastest => Some(ChargeMode::Fast),
        }
    }

    /// Whether a charge at this step can warm the battery enough for the
    /// thermal guard to have any say over it.
    pub fn guarded(self) -> bool {
        !matches!(self, ChargeMode::Plain)
    }
}

/// A module Magisk or KernelSU installed: a folder under
/// `/data/adb/modules` with a `module.prop`, off by a `disable` file and
/// to go by a `remove` file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleRow {
    pub id: String,
    pub name: String,
    pub note: String,
    pub about: String,
    pub enabled: bool,
    pub removing: bool,
    pub pending: bool,
}

/// Where partition images go, from the top of the place they are kept in.
///
/// It is the same folder as `skyward-backup`'s `image::FOLDER`: that crate
/// does the reading and writing at run time, this only spells the path out
/// for it, so the two literals must agree.
pub const IMAGE_FOLDER: &str = "Skyward/backup";

/// A partition's bare image backup: the pages take its metadata alone and
/// never read what it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageCopy {
    /// The partition's name, as the file name carries it.
    pub partition: String,
    /// The file name, `.img` with it: writing back and deleting both find
    /// it by this.
    pub file: String,
    pub size: u64,
    /// What the checksum beside it says; empty where there is no such file.
    pub sha256: Option<String>,
    /// When it was written, by the second; 0 where that cannot be read.
    pub made: i64,
}

/// What the one slider on the images page does: write a partition back, or
/// delete the image.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageAction {
    #[default]
    Restore,
    Delete,
}

/// 一份备份好的 vbmeta：它自己在哪儿、说的是哪一路、回滚索引是多少。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VbmetaCopy {
    /// 这份副本是从哪个槽备份的，写回也写回这个槽。
    pub place: Place,
    /// 副本的文件名，写回时按它找。
    pub name: String,
    /// 名字里说的槽位后缀，`_a` 或 `_b`；说不出时为空。
    pub suffix: String,
    /// 副本的大小，字节。
    pub size: u64,
    /// 副本里读出的回滚索引，或读不出的原因。
    pub rollback: Result<u64, String>,
    /// 备份的时刻，按秒；读不到时为 0。
    pub made: i64,
}

/// 记住的一张网：名字、SSID 与保护方式；密码不在这里，后台从名单里取来去连。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedWlan {
    pub ssid: Vec<u8>,
    pub name: String,
    pub security: Security,
}

/// Choices the pages show and the user changes, and where installing
/// stands.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// The language the pages speak.
    pub lang: Lang,
    /// The language was chosen on the language page, now or at an earlier
    /// start, where otherwise it is the one the system names.
    pub language_chosen: bool,
    pub dark: bool,
    pub brightness: f32,
    /// How long the screen stays on with nothing touched, by its place in
    /// [`SCREEN_OFF`].
    pub screen_off: usize,
    /// The clock and the times on the pages keep the time zone the
    /// installed system is set to, where that is known.
    pub follow_system_zone: bool,
    /// The time zone chosen on its pages, by its place in [`TIME_ZONES`],
    /// which the clock keeps while the system's is not followed or not
    /// known.
    pub time_zone: usize,
    /// The time zone the installed system is set to, as far as it is
    /// known: read from the data partition once it opens, and until then
    /// the one read at an earlier start, or the one the system is built to
    /// start in.
    pub system_zone: Option<SystemZone>,
    /// The time, in Unix seconds and to the minute, at which the time zone
    /// pages tell how far each zone is from UTC.
    pub now: i64,
    pub vibrate: bool,
    /// How strongly the motor taps, from 0 at the slider's left end to 1
    /// at its right.
    pub vibration: f32,
    /// A computer connected over USB is offered internal storage.
    pub file_transfer: bool,
    pub reboot: usize,
    /// What the wipe page has chosen, by place in [`WIPES`].
    pub wipe: [bool; WIPES.len()],
    /// The phone has a cache partition, which the wipe page then offers.
    pub cache_partition: bool,
    /// How many folders of its own the phone keeps logs in on the data
    /// partition, which erasing the logs takes in.
    pub phone_logs: usize,
    pub pattern: Vec<usize>,
    /// How far the swipe-to-confirm knob is dragged, 0 to 1.
    pub confirm: f32,
    /// 控制中心摆的磁贴，按摆放的顺序。
    pub tiles: Vec<crate::app::tiles::Tile>,
    pub install: Install,
    /// Where the package being installed comes from.
    pub source: Source,
    /// The name of the file being installed, when it is one on the phone.
    pub package_name: Option<String>,
    /// What the install script last run showed, its latest lines.
    pub script_output: Vec<String>,
    /// A zip's install script runs only if the zip was signed with one of
    /// the phone's update keys.
    pub check_signature: bool,
    /// The phone keeps its recovery in a partition of each slot, which the
    /// install page then offers to keep Skyward in.
    pub recovery_partitions: bool,
    /// Skyward goes back into the recovery partitions an install writes
    /// over.
    pub keep_recovery: bool,
    /// How Skyward went back into the recovery partitions the install
    /// wrote over, where it did.
    pub reflash: Option<Reflash>,
    /// The mount page's partitions, as the runtime last read them, or why
    /// it could not.
    pub mounts: Result<Vec<MountRow>, String>,
    pub mount_failure: Option<MountFailure>,
    /// Which of [`BACKUP_PARTS`] a backup takes.
    pub backup: [bool; 5],
    /// Where a backup goes.
    pub backup_to: Place,
    pub compress: bool,
    pub verify: bool,
    /// The backups found, newest first, those that cannot be read last.
    pub backups: Vec<BackupEntry>,
    /// The backup the restore page shows, as it was found, and which of its
    /// parts to restore.
    pub restore: Option<(BackupEntry, [bool; 5])>,
    /// Backing up or restoring under way, or how it last ended.
    pub backup_job: Option<BackupJob>,
    /// Which logs to export: the recovery's, the kernel's.
    pub logs: [bool; 2],
    /// Where the logs go: 0 for the temporary folder, 1 for internal
    /// storage.
    pub logs_to: usize,
    /// What the phone's boot control holds of the slots, as the runtime
    /// last read it for the slot or reboot page, or why it could not.
    pub boot_slots: Option<Result<BootSlots, String>>,
    /// The slot picked on the slot page to start next; with none picked,
    /// the page shows the one the boot control starts next.
    pub next_slot: Option<Slot>,
    /// The phone has what a second system needs: boot and init_boot
    /// partitions in both slots, which a switch writes, and recovery
    /// partitions apart from them, which keep Skyward through it.
    pub dual_boot: bool,
    /// The systems, as the runtime last read them, or why it could not;
    /// none until it has.
    pub systems: Option<Result<Overview, String>>,
    /// The system picked on the systems page to start next; with none
    /// picked, the page shows the one that starts.
    pub system_pick: Option<Who>,
    /// Work on the systems under way.
    pub systems_work: Option<SystemsWork>,
    /// Why the second system's start stopped, as its first program told
    /// it, which the systems page shows.
    pub system_notice: Option<String>,
    /// Where the data partition stands, and what is typed at the screen
    /// lock its users' own files wait on.
    pub data: Data,
    pub code: String,
    /// What is typed in the search field.
    pub search: String,
    /// The on-screen keyboard's layer.
    pub layer: Layer,
    /// 拼音输入：拼写、候选、翻页与中/EN 开关。
    pub ime: crate::pinyin::Composition,
    /// The key of the on-screen keyboard, or the choice of a list open over
    /// the page, a finger holds down.
    pub held: Option<Action>,
    /// The folder the file manager shows.
    pub files: Folder,
    /// The order the file manager shows entries in, kept between starts.
    /// 排序那一组收进了面板里：面板开着没有。
    pub sort_panel: bool,
    pub sort: SortKey,
    pub sort_desc: bool,
    pub folders_first: bool,
    /// The folder of internal storage a file to install is chosen in, its
    /// path from the top of the storage.
    pub storage: Folder,
    /// The USB drive plugged in, as the runtime last found it, and the
    /// folder of it a file to install is chosen in, its path from the top
    /// of the drive.
    pub usb_drive: Option<UsbDrive>,
    pub drive: Folder,
    /// The entry the file page describes.
    pub file: Option<FileRow>,
    /// The modules installed, once read; `Err` says why they were not.
    pub modules: Option<Result<Vec<ModuleRow>, String>>,
    /// The place in `modules` of the module the detail page shows.
    pub module_at: Option<usize>,
    /// The place in `modules` of the module asked to be taken away, whose
    /// swipe to confirm the detail page shows.
    pub module_confirm: Option<usize>,
    /// 用户应用，读到之前 `None`；`Err` 说明为什么没读到。
    pub apps: Option<Result<Vec<DataApp>, String>>,
    /// 详情页显示的用户应用在 `apps` 里的位置。
    pub app_at: Option<usize>,
    /// 详情页显示的系统应用在 `sys_apps` 里的位置。
    pub sys_at: Option<usize>,
    /// 系统分区里预装的应用，读到之前 `None`。
    pub sys_apps: Option<Vec<DataApp>>,
    /// 系统应用的停用状态：包名→是否已停用（true=停用）。
    pub app_disabled: Option<std::collections::BTreeMap<String, bool>>,
    /// 刚排队停用/启用的包：包名→要停用(true)还是启用(false)。
    pub app_state_queued: std::collections::BTreeMap<String, bool>,
    /// 请求卸载、等滑动确认的应用在 `apps` 里的位置。
    pub app_confirm: Option<usize>,
    pub fastboot: Fastboot,
    pub erase: Erase,
    pub asked: Asked,
    /// The entry picked to copy or move, while a folder for it is looked
    /// for.
    pub clip: Option<Clip>,
    /// What is typed as an entry's new name.
    pub new_name: String,
    /// The text file the editor page shows, as typed so far.
    pub editor: Option<Editor>,
    /// Deleting the entry the file page shows, or the backup the restore
    /// page shows, was asked for; a swipe confirms it.
    pub asking_delete: bool,
    /// A copy or move waiting on what to do with the names taken where it
    /// goes, and those names.
    pub clash: Option<(Clip, String, Vec<String>)>,
    /// Work on files under way, or how it last ended.
    pub job: Option<FileJob>,
    /// Giving the data partition's files their SELinux labels under way, or
    /// how it last ended.
    pub relabel: Option<RelabelJob>,
    /// The filesystem page's partitions, as the runtime last read them, or
    /// why it could not; none until it has.
    pub filesystems: Option<Result<Vec<FsRow>, String>>,
    /// Which of them the page for one shows, and what it is to do to it:
    /// a repair, which leaves what it holds as it is, until another is
    /// chosen.
    pub fs_chosen: usize,
    pub fs_action: FsAction,
    /// Work on whole partitions under way, or how it last ended.
    pub part_work: Option<PartWork>,
    /// Where an update the system installed stands, as the runtime last
    /// read it.
    pub update: Standing,
    /// The WLAN, as the runtime last told it; none on a phone whose WLAN the
    /// recovery does not bring up.
    pub wlan: Option<Wlan>,
    /// 记住的几张网（名字、SSID、保护方式），最近用过的在前；开机按它挨个试。
    pub wlan_saved: Vec<SavedWlan>,
    /// 开机就打开无线（自动连接）。
    pub wlan_auto: bool,
    /// 连上的网把密码留下（记住密码）。
    pub wlan_keep: bool,
    /// The network the password page is for, and what is typed there.
    pub joining: Option<Network>,
    /// The network the details page is of, as it was found.
    pub details: Option<Network>,
    /// The network the page that adds one is adding.
    pub adding: Option<Adding>,
    /// The password typed on the password page or the page that adds a
    /// network, and whether it shows.
    pub password: String,
    pub show_password: bool,
    /// The screen lock is kept once it opens the data partition, and tried
    /// by itself at the next start. Off unless asked for: a password kept on
    /// the phone is a password someone else may read.
    pub remember_password: bool,
    /// The last credential the phone accepted, where remembering is on.
    pub remembered: Option<String>,
    /// A dark panel keeps the clock and the phone's readings on the glass in
    /// the panel's own doze, rather than being put out. A phone whose driver
    /// names no doze has none of this.
    pub always_on: bool,
    /// The face the dark panel wears while it dozes.
    pub aod_style: AodStyle,
    /// Whether the panel has a doze of its own to offer the switch for.
    pub panel_dozes: bool,
    /// Two taps on the dark panel light it again, where the panel's touch
    /// controller keeps reporting fingers with the panel off.
    pub double_tap: bool,
    /// Whether the panel can be woken by two taps at all.
    pub panel_taps: bool,
    /// The phone maker's update server is known, and the update page asks
    /// it.
    pub update_server: bool,
    pub check: Check,
    pub have: Have,
    /// Downloading the newest system's full package, or how that last
    /// ended.
    pub download: Option<DownloadJob>,
    pub skyward_check: SkywardCheck,
    /// Updating Skyward, or how that last ended.
    pub skyward_job: Option<SkywardJob>,
    /// How fast data went over the network joined in the last second.
    pub traffic: Traffic,
    /// What the charger is giving, as the runtime last read it.
    pub charge: ChargeNow,
    /// How warm the battery is, in tenths of a degree, as last read.
    pub battery_temp: Option<i32>,
    /// How fast the phone is let to charge.
    pub charge_mode: ChargeMode,
    /// The charge is stepped down when the battery passes the limit below.
    pub thermal_guard: bool,
    /// The battery temperature, in whole degrees Celsius, past which the
    /// charge is stepped down.
    pub thermal_limit: u8,
    /// The partitions read from `by-name`, with their sizes, or why they
    /// could not be read.
    pub partitions: Option<Result<Vec<(String, u64)>, String>>,
    /// The partition chosen to export, by its place in the list.
    pub dump_pick: Option<usize>,
    /// The images found, or why they could not be read.
    pub image_copies: Option<Result<Vec<ImageCopy>, String>>,
    /// The image chosen on the images page, by its place in the list.
    pub image_pick: Option<usize>,
    /// What the images page's one slider does.
    pub image_action: ImageAction,
    /// 录屏：录没录、录了多久、录成多大、停在哪（原 s17 `record`，2026-11-21）。
    pub record: Record,
    /// 无线传输文件服务。
    pub serving: Serving,
    /// 是否正在为「服务」挑一个文件夹。
    pub picking: bool,
    /// 在线下载页输入的网址。
    pub fetch_url: String,
    /// 在线下载状态。
    pub fetch: Fetch,
    /// 二维码门户地址（另一台设备打开它提交链接），没有则不显示二维码。
    pub fetch_portal: Option<String>,
    /// KernelSU 现状；页面每次打开重读。
    pub kernel_su: Option<Result<KernelSuStatus, String>>,
    /// KMI 列表里选中的位置。
    pub kernel_su_kmi: Option<usize>,
    /// 本地选的模块路径；`None` 表示用内置模块。
    pub kernel_su_ko: Option<String>,
    /// KernelSU 写入作业；跑着为 `Some`。
    pub kernel_su_job: Option<KernelSuJob>,
    /// 正在下载写入的字节：已下、总（未知为 None）、每秒。
    pub root_bytes: Option<(u64, Option<u64>, u64)>,
    /// 线上最新 KernelSU 版本号。
    pub latest_kernelsu: Option<String>,
    /// 线上最新 Magisk 版本号。
    pub latest_magisk: Option<String>,
    /// 线上版本读取失败。
    pub latest_root_failed: bool,
    /// Magisk 现状。
    pub magisk: Option<Result<MagiskStatus, String>>,
    /// Magisk 写入作业（复用 KernelSuJob）。
    pub magisk_job: Option<KernelSuJob>,
    /// 安装后自动修补选谁。
    pub auto_root: AutoRoot,
    /// AVB 页上读到的、留着的 vbmeta 副本；还没读是 None。
    pub vbmeta_copies: Option<Result<Vec<VbmetaCopy>, String>>,
    /// AVB 页上选中的那份副本。
    pub vbmeta_pick: Option<usize>,
    /// AVB 页上正在问「要不要把选中的那份写回」：这时页底那一滑动是写回。
    pub vbmeta_asking: bool,
    /// 校验启动的两项开关：读到的、页面在滑动前改成的、上次写回说的。
    pub avb: Option<Result<(bool, bool), String>>,
    pub avb_pending: Option<(bool, bool)>,
    pub avb_notice: Option<String>,
}

/// 提供给同网设备的文件夹：没开 / 开了在哪 / 为什么开不了。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Serving {
    #[default]
    Off,
    Running {
        /// 同网浏览器打开的地址。
        at: String,
        /// 已应答的请求数，页面用它表示服务活着。
        served: u64,
    },
    Failed(String),
}

/// 在线下载的状态。
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Fetch {
    #[default]
    Idle,
    Running { done: u64, total: Option<u64> },
    Done { path: String, bytes: u64 },
    Failed(String),
    Stopped,
}

impl Default for State {
    fn default() -> Self {
        State {
            lang: Lang::Hans,
            language_chosen: false,
            dark: false,
            brightness: SLIDER_START,
            // Two minutes.
            screen_off: 3,
            follow_system_zone: true,
            time_zone: listed(FIRST_ZONE).expect("the first zone is one listed"),
            system_zone: None,
            now: 0,
            vibrate: true,
            vibration: SLIDER_START,
            file_transfer: true,
            reboot: 0,
            wipe: [false; WIPES.len()],
            cache_partition: false,
            phone_logs: 0,
            pattern: Vec::new(),
            confirm: 0.0,
            tiles: crate::app::tiles::DEFAULT.to_vec(),
            install: Install::Idle,
            source: Source::Computer,
            package_name: None,
            script_output: Vec::new(),
            check_signature: false,
            recovery_partitions: false,
            keep_recovery: true,
            reflash: None,
            mounts: Ok(Vec::new()),
            mount_failure: None,
            backup: [true, true, false, false, true],
            backup_to: Place::Storage,
            compress: false,
            verify: true,
            backups: Vec::new(),
            restore: None,
            backup_job: None,
            logs: [true, true],
            logs_to: 0,
            boot_slots: None,
            next_slot: None,
            dual_boot: false,
            systems: None,
            system_pick: None,
            systems_work: None,
            system_notice: None,
            data: Data::Closed,
            code: String::new(),
            search: String::new(),
            layer: Layer::Letters,
            ime: crate::pinyin::Composition::default(),
            held: None,
            files: Folder::new("/"),
            sort_panel: false,
            sort: SortKey::Name,
            sort_desc: false,
            folders_first: true,
            storage: Folder::new(""),
            usb_drive: None,
            drive: Folder::new(""),
            file: None,
            modules: None,
            module_at: None,
            module_confirm: None,
            apps: None,
            app_at: None,
            sys_at: None,
            sys_apps: None,
            app_disabled: None,
            app_state_queued: std::collections::BTreeMap::new(),
            app_confirm: None,
            fastboot: Fastboot { running: false, link: UsbLink::Unplugged },
            erase: Erase::default(),
            asked: Asked::default(),
            clip: None,
            new_name: String::new(),
            editor: None,
            asking_delete: false,
            clash: None,
            job: None,
            relabel: None,
            filesystems: None,
            fs_chosen: 0,
            fs_action: FsAction::Repair,
            part_work: None,
            update: Standing::None,
            wlan: None,
            wlan_saved: Vec::new(),
            wlan_auto: false,
            wlan_keep: false,
            joining: None,
            details: None,
            adding: None,
            password: String::new(),
            show_password: false,
            remember_password: false,
            remembered: None,
            always_on: false,
            aod_style: AodStyle::Digits,
            panel_dozes: false,
            double_tap: false,
            panel_taps: false,
            update_server: false,
            check: Check::Idle,
            have: Have::Nothing,
            download: None,
            skyward_check: SkywardCheck::Idle,
            skyward_job: None,
            traffic: Traffic::default(),
            charge: ChargeNow::default(),
            battery_temp: None,
            charge_mode: ChargeMode::default(),
            thermal_guard: true,
            thermal_limit: THERMAL_LIMIT_DEFAULT,
            partitions: None,
            dump_pick: None,
            image_copies: None,
            image_pick: None,
            image_action: ImageAction::Restore,
            record: Record::default(),
            serving: Serving::Off,
            picking: false,
            fetch_url: String::new(),
            fetch: Fetch::Idle,
            fetch_portal: None,
            kernel_su: None,
            kernel_su_kmi: None,
            kernel_su_ko: None,
            kernel_su_job: None,
            root_bytes: None,
            latest_kernelsu: None,
            latest_magisk: None,
            latest_root_failed: false,
            magisk: None,
            magisk_job: None,
            auto_root: AutoRoot::None,
            vbmeta_copies: None,
            vbmeta_pick: None,
            vbmeta_asking: false,
            avb: None,
            avb_pending: None,
            avb_notice: None,
        }
    }
}

impl State {
    /// The modules read for the modules page, or why they could not be.
    pub fn set_modules(&mut self, rows: Result<Vec<ModuleRow>, String>) {
        self.modules = Some(rows);
    }

    /// 用户应用的列表读到了（或没读到）。
    pub fn set_apps(&mut self, list: Result<Vec<DataApp>, String>) {
        self.apps = Some(list);
    }

    /// The key of the on-screen keyboard a finger holds down.
    pub fn key_held(&self) -> Option<Cap> {
        match self.held {
            Some(Action::Type(cap)) => Some(cap),
            _ => None,
        }
    }

    /// The folder the list on page `screen` shows: the file manager's, or
    /// a place's to choose a file to install in.
    pub fn folder(&self, screen: Screen) -> &Folder {
        match screen {
            Screen::Files => &self.files,
            Screen::Choose(Place::Storage) => &self.storage,
            Screen::Choose(Place::UsbDrive) => &self.drive,
            other => unreachable!("{other:?} lists no folder"),
        }
    }

    pub(super) fn folder_mut(&mut self, screen: Screen) -> &mut Folder {
        match screen {
            Screen::Files => &mut self.files,
            Screen::Choose(Place::Storage) => &mut self.storage,
            Screen::Choose(Place::UsbDrive) => &mut self.drive,
            other => unreachable!("{other:?} lists no folder"),
        }
    }

    /// Whether the files of `place` can be read: internal storage once it
    /// is open, a USB drive once the runtime shows it.
    pub fn place_open(&self, place: Place) -> bool {
        match place {
            Place::Storage => self.data.storage_open(),
            Place::UsbDrive => self.usb_drive == Some(UsbDrive::Shown),
        }
    }

    /// Whether a network is joined and has given an address.
    pub fn online(&self) -> bool {
        matches!(&self.wlan, Some(Wlan { joined: Some(j), .. }) if matches!(j.stage, Joining::Connected(_)))
    }

    /// The newest system the update server told of.
    pub fn newest(&self) -> Option<&Release> {
        match &self.check {
            Check::Answered(Some(r)) => Some(r),
            _ => None,
        }
    }

    /// Whether the full package is being downloaded.
    pub fn downloading(&self) -> bool {
        self.download.as_ref().is_some_and(|d| d.outcome.is_none())
    }

    /// Skyward's newest release, as GitHub told of it.
    pub fn skyward_newest(&self) -> Option<&Newest> {
        match &self.skyward_check {
            SkywardCheck::Answered(n) => Some(n),
            _ => None,
        }
    }

    /// Whether Skyward is being updated.
    pub fn updating_skyward(&self) -> bool {
        self.skyward_job.as_ref().is_some_and(|j| j.outcome.is_none())
    }

    /// Whether the phone has the page `screen`: the WLAN page where the
    /// recovery brings the phone's WLAN up, and updating Skyward where the
    /// phone also keeps its recovery in a partition of each slot.
    pub fn offers(&self, screen: Screen) -> bool {
        match screen {
            Screen::Wlan => self.wlan.is_some(),
            Screen::SkywardUpdate => self.wlan.is_some() && self.recovery_partitions,
            Screen::Systems => self.dual_boot,
            _ => true,
        }
    }
}

/// 录一段：开着没有，录了多久，录成多大，以及计时胶囊停在哪儿。
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    /// 这一段开着没有。
    pub on: bool,
    /// 这一段开始的时间，毫秒。
    pub since: u64,
    /// 写进去的文件，显示用。
    pub file: String,
    /// 规格，如 `600×1304 · 30 帧`。
    pub spec: String,
    /// 已录多久，形如 `0:42`；由 `tick` 每秒换一次。
    pub elapsed: String,
    /// 写进文件的帧数，收尾时由外面报回来。
    pub frames: u64,
    /// 分辨率，[`crate::record::SCALES`] 里的第几个。
    pub scale: usize,
    /// 画质，[`crate::record::QUALITIES`] 里的第几个。
    pub quality: usize,
    /// 帧率，[`crate::record::RATES`] 里的第几个。
    pub fps: usize,
    /// 容器：0 是 AVI，1 是 MP4。
    pub format: usize,
    /// 计时胶囊摆在哪儿：左上角的 dp 坐标，`None` 是默认的右上角。
    pub pill: Option<(f32, f32)>,
    /// 按了暂停，这一段停在那儿。
    pub paused: bool,
    /// 停下的时刻，毫秒。
    pub paused_at: u64,
    /// 这一段一共停了多久，毫秒：已录时长要把它减掉。
    pub held: u64,
}

impl Default for Record {
    /// 一上来是标准档：面板的一半、中等画质、30 帧 —— 编码有富余，画面真在动。
    fn default() -> Self {
        Record {
            on: false,
            since: 0,
            file: String::new(),
            spec: String::new(),
            elapsed: String::new(),
            frames: 0,
            scale: crate::record::DEFAULT_SCALE,
            quality: crate::record::DEFAULT_QUALITY,
            fps: crate::record::DEFAULT_FPS,
            format: 0,
            pill: None,
            paused: false,
            paused_at: 0,
            held: 0,
        }
    }
}

/// 录屏页上那几条能改的：分辨率、画质、帧率、容器。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordSetting {
    Scale,
    Quality,
    Fps,
    Format,
}
