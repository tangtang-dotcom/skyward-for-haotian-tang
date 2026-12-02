//! 数据分区与系统分区里装着的应用：读、看、卸、停用。

use super::*;

impl App {
    /// 用户应用的列表，读到之前 `None`；`Err` 说明为什么没读到。
    pub fn apps(&self) -> Option<&Result<Vec<DataApp>, String>> {
        self.state.apps.as_ref()
    }

    /// 应用列表读到了（或没读到），换上新的一份。
    pub fn set_apps(&mut self, list: Result<Vec<DataApp>, String>) {
        self.state.set_apps(list);
        self.refresh();
    }

    /// 第 `at` 条应用的名字解析出来了：补进列表（图标不画）。
    pub fn data_app_enriched(&mut self, at: usize, label: String) {
        if let Some(Ok(list)) = &mut self.state.apps
            && let Some(a) = list.get_mut(at)
        {
            a.label = label;
        }
        self.refresh();
    }

    /// 系统分区里预装的应用，读到之前 `None`。
    pub fn sys_apps(&self) -> Option<&Vec<DataApp>> {
        self.state.sys_apps.as_ref()
    }

    pub fn set_sys_apps(&mut self, list: Vec<DataApp>) {
        self.state.sys_apps = Some(list);
        self.refresh();
    }

    /// 系统应用的停用状态，按包名读到的那些（true=已停用）。
    pub fn set_app_disabled(&mut self, states: std::collections::BTreeMap<String, bool>) {
        self.state.app_disabled = Some(states);
        self.refresh();
    }

    /// 停用/启用已排进 `pm-queue`，页面那一行跟着翻面，系统下次启动执行。
    pub fn app_state_queued(&mut self, package: &str, disable: bool, now: u64) {
        self.state.app_state_queued.insert(package.to_string(), disable);
        let l = self.state.lang;
        let said = if disable {
            l.among("下次启动系统时停用", "下次啟動系統時停用", "Disabled when the system next starts")
        } else {
            l.among("下次启动系统时启用", "下次啟動系統時啟用", "Enabled when the system next starts")
        };
        self.say(&format!("{package}：{said}"), now);
        self.refresh();
    }
}
