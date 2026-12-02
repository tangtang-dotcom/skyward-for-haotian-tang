//! Writing a Root manager (KernelSU or Magisk) into the current slot's boot
//! image, and reading what the phone runs.
//!
//! This is a **stub**: the UI layer is complete, but the downloads, boot-image
//! patching and partition writing are not wired in yet. Every operation here
//! reports back honestly ("not connected yet") or returns a safe empty
//! default, so the pages open and navigate without touching the device. The
//! real work is marked with `TODO(接入):`.
#![allow(dead_code)]

use anyhow::Result;
use skyward_info::DeviceInfo;
use skyward_net::http::Servers;
use skyward_ui::app::{KernelSuEnd, KernelSuStage, KernelSuStatus, KmiRow, MagiskStatus};
use skyward_vab::Slot;

/// Writing is done on a thread of its own: how far it has come is told back
/// as [`Event`]s, and its progress is read from [`Worker::bytes`].
pub enum Task {
    InstallKernelSu { kmi: String, slot: Option<Slot>, servers: Servers, module: Option<String> },
    RestoreKernelSu,
    InstallMagisk { slot: Option<Slot>, servers: Servers },
    RestoreMagisk,
}

/// What a running [`Worker`] tells the loop.
pub enum Event {
    Stage(KernelSuStage),
    Fetched(String),
    Fallback(String),
    Ended(KernelSuEnd),
}

/// What reading the online latest versions tells back.
pub enum VersionEvent {
    /// The latest KernelSU version and the latest Magisk version, either of
    /// which is `None` when it could not be read.
    Done(Option<String>, Option<String>),
}

/// Reading the online latest version numbers.
pub struct Versions {
    worker: skyward_sys::worker::Worker<VersionEvent>,
}

impl Versions {
    pub fn start(_servers: Servers) -> Result<Versions> {
        // TODO(接入): 用 KERNELSU_LATEST / MAGISK_LATEST 问 GitHub 的 latest，
        // 解析出 tag_name。现在立即回报「都没读到」，页面显示「未获取」。
        let worker = skyward_sys::worker::Worker::start("root-versions", |tell| {
            tell.tell(VersionEvent::Done(None, None));
        })?;
        Ok(Versions { worker })
    }

    pub fn fd(&self) -> std::os::fd::RawFd {
        self.worker.fd()
    }

    pub fn events(&self) -> Vec<VersionEvent> {
        self.worker.events()
    }
}

/// A running write job.
pub struct Worker {
    worker: skyward_sys::worker::Worker<Event>,
    bytes: std::sync::Mutex<(u64, Option<u64>)>,
    stop: std::sync::atomic::AtomicBool,
}

impl Worker {
    pub fn start(_task: Task) -> Result<Worker> {
        // TODO(接入): 真正执行 task —— 下载 ksud/模块/管理器或 Magisk APK，
        // 备份原厂 boot、打补丁、写回当前槽，并按 KernelSuStage 逐段上报
        // Stage / Fetched / Fallback / Ended。现在立即回报「未接入」。
        let worker = skyward_sys::worker::Worker::start("root", |tell| {
            tell.tell(Event::Ended(KernelSuEnd::Failed("未接入".into())));
        })?;
        Ok(Worker {
            worker,
            bytes: std::sync::Mutex::new((0, None)),
            stop: std::sync::atomic::AtomicBool::new(false),
        })
    }

    pub fn stop(&self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn bytes(&self) -> (u64, Option<u64>) {
        *self.bytes.lock().expect("the root worker's byte counter")
    }

    pub fn fd(&self) -> std::os::fd::RawFd {
        self.worker.fd()
    }

    pub fn events(&self) -> Vec<Event> {
        self.worker.events()
    }
}

/// What the phone and KernelSU's payloads say before anything is written.
pub fn status(info: &DeviceInfo) -> Result<KernelSuStatus, String> {
    // TODO(接入): 读 /data/adb/ksu 判断是否已装；读槽位备份记录判断是否有
    // 原厂 boot 可恢复。现在把 KMI 列表（skyward-root 的静态数据）摆出来让
    // 页面可选，安装状态一律报「未安装」。
    let kmis: Vec<KmiRow> = skyward_root::KMIS
        .iter()
        .map(|k| KmiRow { id: k.id.into(), android: k.android, kernel: k.kernel.into(), target: k.target.name().into() })
        .collect();
    let default = skyward_root::default(info.android.as_deref(), &info.kernel)
        .and_then(|k| kmis.iter().position(|row| row.id == k.id));
    Ok(KernelSuStatus {
        installed: false,
        has_backup: false,
        backup_target: None,
        version: None,
        unlocked: info.boot.unlocked.unwrap_or(false),
        slot: info.slot.map(|s| s.letter().to_string()),
        default,
        kmis,
    })
}

/// What the phone and Magisk's APK say before anything is written.
pub fn magisk_status(info: &DeviceInfo) -> Result<MagiskStatus, String> {
    // TODO(接入): 读 /data/adb/magisk 判断是否已装，读备份记录与目标分区。
    let target = info.slot.map(|s| format!("init_boot{}", s.suffix())).unwrap_or_else(|| "boot".to_string());
    Ok(MagiskStatus {
        installed: false,
        has_backup: false,
        backup_target: None,
        version: None,
        unlocked: info.boot.unlocked.unwrap_or(false),
        slot: info.slot.map(|s| s.letter().to_string()),
        target,
    })
}

/// Which Root manager is installed, if either is.
pub enum InstalledRoot {
    KernelSu,
    Magisk,
}

/// The Root manager the phone currently runs, if one is installed.
pub fn installed_root() -> Option<InstalledRoot> {
    // TODO(接入): 探 /data/adb/ksu 与 /data/adb/magisk。
    None
}

/// The KMI to patch the next slot with after an update, following the
/// auto-patch choice.
pub fn auto_kmi(_info: &DeviceInfo) -> Option<String> {
    // TODO(接入): 依 auto_root 与内核版本选 KMI。
    None
}

/// The local kernel module to write with the auto-patch, if one is set.
pub fn auto_module() -> Result<Option<String>, String> {
    // TODO(接入): 读设置的本地模块路径。
    Ok(None)
}
