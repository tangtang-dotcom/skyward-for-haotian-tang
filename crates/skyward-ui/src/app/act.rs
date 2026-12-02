//! What a control does once it is tapped, typed on or swiped.

#![allow(clippy::collapsible_if, clippy::if_same_then_else)]
use super::*;
use crate::tr;

impl App {
    /// Carry out a tapped control.
    pub(super) fn act(&mut self, action: Action, now: u64) -> Vec<Effect> {
        let l = self.state.lang;
        // 拼音条自己的三格：中/EN、候选字、翻页。
        if matches!(action, Action::ImeToggle | Action::ImePick(_) | Action::ImePage(_)) {
            return self.ime_action(action);
        }
        match action {
            Action::Open(s) => {
                if s == Screen::Serve {
                    self.state.picking = false;
                }
                if s == Screen::Search && self.screen() == Screen::Home {
                    // The bar moves up from where it stands unfolded: a
                    // page easing there for the keys gets there at once.
                    if let Some((rest, _)) = self.seek.take() {
                        self.top_mut().1 = rest;
                    }
                    self.start_morph(true, now);
                    self.push(s);
                } else {
                    self.open(s);
                }
                return self.arrive_at(s);
            }
            Action::OpenData => return self.open_data(),
            // The order the file manager shows entries in: the key cycles, the
            // side turns, and the folders stay on top or mix in.
            Action::SortPanel(on) => {
                self.state.sort_panel = on;
                self.refresh();
            }
            Action::SortTo(key) => {
                self.state.sort = key;
                self.state.sort_panel = false;
                self.resort_files();
                return vec![Effect::KeepSort(self.state.sort, self.state.sort_desc, self.state.folders_first)];
            }
            Action::SortDesc(desc) => {
                self.state.sort_desc = desc;
                self.state.sort_panel = false;
                self.resort_files();
                return vec![Effect::KeepSort(self.state.sort, self.state.sort_desc, self.state.folders_first)];
            }
            Action::CycleSort => {
                self.state.sort = match self.state.sort {
                    SortKey::Name => SortKey::Size,
                    SortKey::Size => SortKey::Modified,
                    SortKey::Modified => SortKey::Type,
                    SortKey::Type => SortKey::Name,
                };
                self.resort_files();
                return vec![Effect::KeepSort(self.state.sort, self.state.sort_desc, self.state.folders_first)];
            }
            Action::ToggleSortOrder => {
                self.state.sort_desc = !self.state.sort_desc;
                self.resort_files();
                return vec![Effect::KeepSort(self.state.sort, self.state.sort_desc, self.state.folders_first)];
            }
            Action::ToggleFoldersFirst => {
                self.state.folders_first = !self.state.folders_first;
                self.resort_files();
                return vec![Effect::KeepSort(self.state.sort, self.state.sort_desc, self.state.folders_first)];
            }
            Action::FetchStart => {
                let url = self.state.fetch_url.trim().to_string();
                if url.is_empty() {
                    self.say(self.state.lang.among("请先输入网址", "請先輸入網址", "Type an address first"), now);
                } else if self.fetching() {
                    self.say(self.state.lang.among("已有下载在进行", "已有下載在進行", "A download is under way"), now);
                } else {
                    self.state.fetch = Fetch::Running { done: 0, total: None };
                    return vec![Effect::Fetch(url)];
                }
            }
            Action::FetchStop => {
                if self.fetching() {
                    return vec![Effect::StopFetch];
                }
            }
            Action::FetchFromFile => {
                let at = "/sdcard/Download/link.txt";
                match std::fs::read_to_string(at) {
                    Ok(text) => {
                        let url = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("").to_string();
                        let said = match url.is_empty() {
                            true => self.state.lang.among("文件里没有链接", "檔案裡沒有連結", "The file holds no link").to_string(),
                            false => {
                                self.state.fetch_url = url;
                                tr!(self.state.lang, "已从文件读入链接", "已從檔案讀入連結", "The link was taken from the file").to_string()
                            }
                        };
                        self.say(&said, now);
                    }
                    Err(e) => {
                        let said = format!("{at}: {e}");
                        self.say(&said, now);
                    }
                }
                self.dirty = true;
            }
            Action::ServeToggle => {
                let on = !matches!(self.state.serving, Serving::Running { .. });
                return vec![Effect::Serve(on)];
            }
            Action::ServePick => {
                self.state.picking = true;
                return self.act(Action::Open(Screen::Files), now);
            }
            Action::ServeUseHere => {
                self.state.picking = false;
                let mut fx = self.act(Action::Open(Screen::Serve), now);
                fx.insert(0, Effect::Serve(true));
                return fx;
            }
            Action::Skip => {
                self.leave(true);
                if self.stack.len() > 1 {
                    self.stack.pop();
                } else {
                    *self.top_mut() = (Screen::Home, 0.0, Focus::Unset);
                }
                self.settle_page();
                self.refresh();
            }
            Action::Back | Action::CloseSearch => return self.back(now),
            Action::Theme { dark } => {
                if self.state.dark != dark {
                    self.state.dark = dark;
                    self.refresh();
                }
            }
            // The switch moves at once; the runtime then tells how the WLAN
            // came up, or went off.
            Action::Toggle(Switch::Wlan) => {                let w = self.state.wlan.as_mut().expect("the WLAN switch shows on a phone whose WLAN is brought up");
                let on = matches!(w.power, Power::Off | Power::Failed(_));
                *w = Wlan { power: if on { Power::Starting } else { Power::Off }, ..Wlan::default() };
                self.refresh();
                return vec![Effect::Wlan(on)];
            }
            // The zone the system's gave the clock stays as the one chosen,
            // where it is one the pages list.
            Action::Toggle(Switch::SystemTimeZone) => {
                if self.state.follow_system_zone
                    && let Some(at) = self.state.zone_listed()
                {
                    self.state.time_zone = at;
                }
                self.state.follow_system_zone.toggle();
                self.refresh();
            }
            // The face the panel wears while it dozes goes round the three, the
            // digits the recovery has always drawn first.
            Action::AodStyle => {
                self.state.aod_style = self.state.aod_style.next();
                self.refresh();
            }
            // A charge step is one of a set of three rather than a switch:
            // tapping the one already kept changes nothing, and a kept one is
            // the runtime's to write down and to reach the phone at the next
            // start.
            Action::Toggle(Switch::ChargeStep(mode)) => {
                if self.state.charge_mode == mode {
                    return Vec::new();
                }
                self.state.charge_mode = mode;
                self.refresh();
                return vec![Effect::ChargeStep(mode)];
            }
            // The thermal guard is shown only where a step guarded, so the
            // plain step turns it away rather than flipping a switch the page
            // keeps from offering.
            Action::Toggle(Switch::ThermalGuard) if !self.state.charge_mode.guarded() => {
                return Vec::new();
            }
            Action::Toggle(switch) => {
                let on = match switch {
                    Switch::Vibrate => &mut self.state.vibrate,
                    Switch::FileTransfer => &mut self.state.file_transfer,
                    Switch::Compress => &mut self.state.compress,
                    Switch::Verify => &mut self.state.verify,
                    Switch::Signature => &mut self.state.check_signature,
                    Switch::KeepRecovery => &mut self.state.keep_recovery,
                    Switch::ShowPassword => &mut self.state.show_password,
                    Switch::RememberPassword => &mut self.state.remember_password,
                    Switch::AlwaysOn => &mut self.state.always_on,
                    Switch::DoubleTap => &mut self.state.double_tap,
                    Switch::WlanAuto => &mut self.state.wlan_auto,
                    Switch::WlanKeep => &mut self.state.wlan_keep,
                    Switch::ThermalGuard => &mut self.state.thermal_guard,
                    Switch::Wlan | Switch::SystemTimeZone | Switch::ChargeStep(_) => {
                        unreachable!("the switch is turned above")
                    }
                };
                *on = !*on;
                let now_on = *on;
                self.refresh();
                if switch == Switch::FileTransfer {
                    return vec![Effect::FileTransfer(now_on)];
                }
                if switch == Switch::WlanAuto {
                    return vec![Effect::WlanAuto(now_on)];
                }
                if switch == Switch::WlanKeep {
                    return vec![Effect::WlanKeep(now_on)];
                }
                // Turning remembering off takes the kept credential away,
                // not only the copy the pages hold: a password left on the
                // phone after the switch was turned off is the one thing the
                // switch promises not to do.
                if switch == Switch::RememberPassword && !now_on {
                    self.state.remembered = None;
                    return vec![Effect::RememberPassword(None)];
                }
            }
            Action::MountToggle(i) => {
                if self.state.mount_failure.take().is_some() {
                    self.refresh();
                }
                let row = &self.state.mounts.as_ref().expect("a partition toggled is one the page lists")[i];
                let base = row.base.clone();
                return vec![if row.mounted { Effect::Unmount(base) } else { Effect::Mount(base) }];
            }
            Action::RebootTarget(i) => {
                self.state.reboot = i;
                self.refresh();
            }
            // Everything takes in every part, so choosing it leaves the
            // parts out, and choosing a part on its own leaves it out.
            Action::WipeItem(item) => {
                let k = WIPES.iter().position(|&w| w == item).expect("the page offers only what it lists");
                let on = !self.state.wipe[k];
                match (on, item) {
                    (true, Wipe::All) => {
                        self.state.wipe = [false; WIPES.len()];
                        self.state.wipe[k] = true;
                    }
                    (true, _) => {
                        self.state.wipe[0] = false;
                        self.state.wipe[k] = true;
                    }
                    (false, _) => self.state.wipe[k] = false,
                }
                self.refresh();
            }
            Action::Confirm(_) => self.say(l.pick(texts::toast::SLIDE_RIGHT), now),
            Action::Slider(_) | Action::Pattern => {}
            Action::Sideload => match self.state.install {
                Install::Idle | Install::Finished { .. } => {
                    self.begin_install(Install::Starting, Source::Computer, None);
                    if self.screen() == Screen::Installing {
                        self.refresh();
                    } else {
                        self.open(Screen::Installing);
                    }
                    return vec![Effect::Sideload];
                }
                _ => self.say(l.pick(INSTALL_UNFINISHED), now),
            },
            Action::FlashPartition(k) => {
                if let Install::Choosing(choice) = &mut self.state.install {
                    choice.partition = k;
                    self.refresh();
                }
            }
            Action::FlashSlots(pick) => {
                if let Install::Choosing(choice) = &mut self.state.install {
                    choice.pick = pick;
                    self.refresh();
                }
            }
            Action::SystemSize(k) => {
                if let Install::SystemChoosing(choice) = &mut self.state.install {
                    choice.size = k;
                    self.refresh();
                }
            }
            Action::PickSystem(who) => {
                if self.state.systems_work.is_none() {
                    self.state.system_pick = Some(who);
                    self.state.asking_delete = false;
                    self.state.confirm = 0.0;
                    self.refresh();
                }
            }
            Action::RebootTo(target) => return vec![Effect::Reboot(target)],
            Action::EnterRecovery => return vec![Effect::EnterRecovery],
            Action::Dismiss => {
                self.stack = vec![(Screen::Home, 0.0, Focus::Unset)];
                self.settle_page();
                self.refresh();
                return vec![Effect::Dismiss];
            }
            Action::PickEntry(op) => {
                let path = self.entry_path();
                self.state.clip = Some(Clip { op, path });
                return self.back(now);
            }
            // A folder cannot go inside itself, and an entry moved to the
            // folder it is in stays put: the entry stays picked for another
            // folder.
            Action::Paste => {
                let clip = self.state.clip.clone().expect("only a picked entry is pasted");
                let (path, folder) = (std::path::Path::new(&clip.path), std::path::Path::new(&self.state.files.path));
                let name = path.file_name().map_or_else(|| clip.path.clone(), |n| n.to_string_lossy().into_owned());
                if folder.starts_with(path) {
                    self.say(&texts::toast::inside_itself(l, name), now);
                } else if clip.op == FileOp::Move && path.parent() == Some(folder) {
                    self.say(&texts::toast::already_there(l, name), now);
                } else {
                    return vec![Effect::Paste { op: clip.op, path: clip.path, into: self.state.files.path.clone(), clash: None }];
                }
            }
            Action::Unpick => {
                self.state.clip = None;
                self.refresh();
            }
            Action::RenameEntry => {
                self.state.new_name = self.state.file.as_ref().expect("the file page shows an entry").name.clone();
                self.state.layer = Layer::Letters;
                self.open(Screen::Rename);
            }
            Action::EditEntry => return vec![Effect::OpenText(self.entry_path())],
            Action::InstallEntry => {
                let size = self.state.file.as_ref().expect("the file page shows an entry").size;
                return self.install_opened(self.entry_path(), size, now);
            }
            Action::SaveText => {
                let ed = self.state.editor.as_ref().expect("the editor page shows a file");
                return vec![Effect::SaveText { path: ed.path.clone(), text: ed.text() }];
            }
            Action::OpenPermissions => self.open(Screen::Permissions),
            Action::ModeBit(bit) => {
                let mode = self.state.file.as_ref().expect("the permissions page shows an entry").mode;
                return vec![Effect::SetMode { path: self.entry_path(), mode: (mode ^ bit) & 0o7777 }];
            }
            Action::AskDelete => {
                self.state.asking_delete = true;
                self.state.confirm = 0.0;
                self.refresh();
            }
            Action::Resolve(choice) => {
                let (clip, into, _) = self.state.clash.take().expect("a choice answers a clash");
                self.leave(true);
                self.stack.pop();
                self.settle_page();
                self.refresh();
                // Skipping the one entry picked leaves nothing to do.
                if choice == ClashChoice::Skip {
                    self.state.clip = None;
                    return Vec::new();
                }
                return vec![Effect::Paste { op: clip.op, path: clip.path, into, clash: Some(choice) }];
            }
            Action::StopJob => {
                let job = self.state.job.as_mut().expect("only work under way is stopped");
                if job.outcome.is_none() && !job.stopping {
                    job.stopping = true;
                    self.refresh();
                    return vec![Effect::StopJob];
                }
            }
            Action::StopRelabel => {
                let job = self.state.relabel.as_mut().expect("only work under way is stopped");
                if job.outcome.is_none() && !job.stopping {
                    job.stopping = true;
                    self.refresh();
                    return vec![Effect::StopRelabel];
                }
            }
            Action::OpenFilesystem(k) => {
                self.state.fs_chosen = k;
                self.state.fs_action = FsAction::Repair;
                self.open(Screen::Filesystem);
            }
            Action::ChooseFs(choice) => {
                let row = self.fs_row().expect("the page of a partition shows one that was read");
                let action = match choice {
                    FsChoice::Repair => FsAction::Repair,
                    FsChoice::Remake(k) => FsAction::Remake(row.others[k].clone()),
                };
                self.state.fs_action = action;
                self.refresh();
            }
            Action::ScreenOff(k) => {
                self.state.screen_off = k;
                self.refresh();
            }
            Action::TimeZone(k) => {
                self.state.time_zone = k;
                self.state.follow_system_zone = false;
                self.refresh();
            }
            Action::Language(l) => {
                self.state.lang = l;
                self.state.language_chosen = true;
                self.refresh();
            }
            Action::BackupPart(k) => {
                self.state.backup[k].toggle();
                self.refresh();
            }
            Action::BackupTo(place) => {
                self.state.backup_to = place;
                self.refresh();
            }
            // 一圈开关把页面上的校验翻过来，页底那一滑动把两个一起写回。
            Action::Avb(which) => {
                let (mut verity, mut verification) = match (self.state.avb_pending, &self.state.avb) {
                    (Some(pending), _) => pending,
                    (None, Some(Ok(now))) => *now,
                    _ => (true, true),
                };
                if which {
                    verification = !verification;
                } else {
                    verity = !verity;
                }
                self.state.avb_pending = Some((verity, verification));
                self.refresh();
            }
            Action::VbmetaKeep => {
                let place = self.state.backup_to;
                if !self.state.place_open(place) {
                    self.say(l.among("这个位置现在读不到", "這個位置現在讀不到", "That place cannot be read just now"), now);
                    return Vec::new();
                }
                return vec![Effect::KeepVbmeta(place)];
            }
            // 选一份副本：页面底下的滑动从写开关换成写回这份。
            Action::VbmetaPick(k) => {
                self.state.vbmeta_pick = Some(k);
                self.state.vbmeta_asking = false;
                self.state.confirm = 0.0;
                self.refresh();
            }
            // 问要不要把选中的那份写回。
            Action::VbmetaAsk(ask) => {
                if self.state.vbmeta_pick.is_none() && ask {
                    self.say(l.among("先选一份副本", "先選一份備份", "Choose a copy first"), now);
                } else if self.state.vbmeta_asking != ask {
                    self.state.vbmeta_asking = ask;
                    self.state.confirm = 0.0;
                    self.refresh();
                }
            }
            // All a backup holds is ticked to restore at first.
            Action::OpenBackup(i) => {
                let entry = self.state.backups[i].clone();
                let parts = entry.held.as_ref().map_or([false; 5], |h| h.parts);
                self.state.restore = Some((entry, parts));
                self.state.asking_delete = false;
                self.open(Screen::RestoreBackup);
            }
            Action::RestorePart(k) => {
                let (_, parts) = self.state.restore.as_mut().expect("the restore page shows a backup");
                parts[k].toggle();
                self.refresh();
            }
            Action::StopBackup => {
                let job = self.state.backup_job.as_mut().expect("only work under way is stopped");
                if job.outcome.is_none() && !job.stopping {
                    job.stopping = true;
                    self.refresh();
                    return vec![Effect::StopBackup];
                }
            }
            Action::LogPart(k) => {
                self.state.logs[k].toggle();
                self.refresh();
            }
            Action::LogsTo(k) => {
                self.state.logs_to = k;
                self.refresh();
            }
            Action::ExportLogs => {
                let ([recovery, kernel], storage) = (self.state.logs, self.state.logs_to == 1);
                if !recovery && !kernel {
                    self.say(l.pick(texts::toast::CHOOSE_LOGS), now);
                } else if storage && !self.state.data.storage_open() {
                    self.say(l.pick(DECRYPT_FIRST), now);
                } else {
                    return vec![Effect::ExportLogs { recovery, kernel, storage }];
                }
            }
            Action::PickSlot(slot) => {
                self.state.next_slot = Some(slot);
                self.refresh();
            }
            // 拼音条先吃掉按键：字母进拼写、空格回车落字，返回 true 就不往下走。
            Action::Type(cap) if self.ime_key(cap) => return Vec::new(),
            Action::Type(cap) if self.screen() == Screen::Terminal => return self.term_typed(cap),
            Action::Type(cap) if self.screen() == Screen::Editor => self.edit_typed(cap),
            Action::Type(cap) => return self.type_key(cap, now),
            Action::TermKey(key) if self.screen() == Screen::Editor => {
                let ed = self.state.editor.as_mut().expect("the editor page shows a file");
                match key {
                    TermKey::Tab => ed.insert('\t'),
                    TermKey::Left => ed.left(),
                    TermKey::Up => ed.up(),
                    TermKey::Down => ed.down(),
                    TermKey::Right => ed.right(),
                    TermKey::Esc | TermKey::Ctrl => unreachable!("the editor's row has no {key:?}"),
                }
                self.edits += 1;
                self.refresh_text();
            }
            Action::TermKey(key) => {
                let Some(term) = self.term.as_mut() else { return Vec::new() };
                let bytes = term.key(key);
                let running = term.running;
                self.refresh();
                if running && !bytes.is_empty() {
                    return vec![Effect::TermInput(bytes)];
                }
            }
            Action::ClearSearch => {
                self.state.search.clear();
                self.edits += 1;
                self.refresh();
            }
            Action::OpenEntry(i) => {
                let entry = self.state.files.entry(i).clone();
                match entry.kind {
                    FileKind::Folder { .. } | FileKind::Link { folder: true, .. } => {
                        let scroll = self.top().1;
                        self.state.files.leave(scroll);
                        return vec![Effect::ReadDir(self.state.files.inside(&entry.name))];
                    }
                    FileKind::File if matches!(files::file_type(&entry.name), FileType::Text | FileType::Code) => {
                        return vec![Effect::OpenText(self.state.files.inside(&entry.name))];
                    }
                    _ if installs(&entry) => {
                        let path = self.state.files.inside(&entry.name);
                        return self.install_opened(path, entry.size, now);
                    }
                    FileKind::File | FileKind::Link { folder: false, .. } | FileKind::Special => {
                        self.state.file = Some(entry);
                        self.open(Screen::FileInfo);
                    }
                }
            }
            // A shell already running goes to the folder; otherwise one starts
            // there.
            Action::TerminalHere => {
                let folder = self.state.files.path.clone();
                let running = self.term.as_ref().is_some_and(|term| term.running);
                self.open(Screen::Terminal);
                self.state.layer = Layer::Letters;
                if running {
                    return vec![Effect::ShellTo(folder)];
                }
                self.shell_folder = folder.clone();
                return vec![Effect::StartShell(folder)];
            }
            Action::ChooseEntry(i) => {
                let screen = self.screen();
                let Screen::Choose(place) = screen else { unreachable!("only a place's folder is chosen in") };
                let folder = self.state.folder(screen);
                let entry = folder.entry(i).clone();
                let path = folder.inside(&entry.name);
                match entry.kind {
                    FileKind::Folder { .. } | FileKind::Link { folder: true, .. } => {
                        let scroll = self.top().1;
                        self.state.folder_mut(screen).leave(scroll);
                        return vec![Effect::ReadPlace(place, path)];
                    }
                    FileKind::File | FileKind::Link { folder: false, .. } => return self.install_file(place, path, entry.size, now),
                    FileKind::Special => unreachable!("a place lists no special files"),
                }
            }
            Action::OpenAncestor(depth) => {
                let screen = self.screen();
                if let Some(path) = self.state.folder(screen).ancestor(depth) {
                    return vec![match screen {
                        Screen::Choose(place) => Effect::ReadPlace(place, path),
                        _ => Effect::ReadDir(path),
                    }];
                }
            }
            Action::JoinNetwork(i) => {
                let w = self.state.wlan.as_ref().expect("networks show on a phone whose WLAN is brought up");
                // A scan may have changed the list since the page was drawn.
                let Some(network) = w.networks.get(i).cloned() else { return Vec::new() };
                if w.joined.as_ref().is_some_and(|j| j.ssid == network.ssid) {
                    return self.act(Action::OpenJoined, now);
                }
                match network.security {
                    Security::Wep => self.say(l.pick(texts::toast::WEP_UNSUPPORTED), now),
                    Security::Enterprise => self.say(l.pick(texts::toast::ENTERPRISE_UNSUPPORTED), now),
                    s if s.password() => self.ask_password(network),
                    _ => {
                        return vec![Effect::JoinWlan {
                            ssid: network.ssid,
                            name: network.name,
                            security: network.security,
                            password: Secret::default(),
                        }]
                    }
                }
            }
            Action::NetworkDetails(i) => {
                let w = self.state.wlan.as_ref().expect("networks show on a phone whose WLAN is brought up");
                let Some(network) = w.networks.get(i).cloned() else { return Vec::new() };
                self.state.details = Some(network);
                self.open(Screen::WlanNetwork);
            }
            Action::OpenJoined => {
                let w = self.state.wlan.as_ref().expect("a network is chosen on a phone whose WLAN is brought up");
                let Some(j) = w.joined.clone() else { return Vec::new() };
                // As found, where it still is; as it was chosen otherwise.
                let found = w.networks.iter().find(|n| n.ssid == j.ssid).cloned();
                let network = found.unwrap_or(Network {
                    ssid: j.ssid,
                    name: j.name,
                    signal: 0,
                    frequency: 0,
                    bands: Default::default(),
                    security: j.security,
                });
                if j.stage == Joining::WrongPassword {
                    self.ask_password(network);
                } else {
                    self.state.details = Some(network);
                    self.open(Screen::WlanNetwork);
                }
            }
            Action::JoinKept(k) => {
                if let Some(saved) = self.state.wlan_saved.get(k).cloned() {
                    return vec![Effect::JoinKept { ssid: saved.ssid, name: saved.name, security: saved.security }];
                }
            }
            Action::KeptDetails(k) => {
                if let Some(saved) = self.state.wlan_saved.get(k) {
                    let network = Network {
                        ssid: saved.ssid.clone(),
                        name: saved.name.clone(),
                        signal: 0,
                        frequency: 0,
                        bands: Default::default(),
                        security: saved.security,
                    };
                    self.state.details = Some(network);
                    self.open(Screen::WlanNetwork);
                }
            }
            Action::ForgetKept(k) => {
                if let Some(saved) = self.state.wlan_saved.get(k) {
                    return vec![Effect::ForgetKept { ssid: saved.ssid.clone() }];
                }
            }
            Action::LeaveNetwork => {
                let here = self.state.details.as_ref().map(|n| n.ssid.clone());
                let joined = self.state.wlan.as_ref().and_then(|w| w.joined.as_ref()).map(|j| j.ssid.clone());
                let mut fx = self.back(now);
                match here {
                    Some(ssid) => {
                        let saved = self.state.wlan_saved.iter().any(|s| s.ssid == ssid);
                        if saved {
                            fx.push(Effect::ForgetKept { ssid: ssid.clone() });
                            self.state.wlan_saved.retain(|s| s.ssid != ssid);
                        }
                        if Some(ssid) == joined || !saved {
                            fx.push(Effect::LeaveWlan);
                        }
                    }
                    None => fx.push(Effect::LeaveWlan),
                }
                return fx;
            }
            Action::Rescan => return vec![Effect::ScanWlan],
            Action::AddNetwork => {
                self.state.adding = Some(Adding { name: String::new(), security: Security::Open, field: Field::Name, choosing: false });
                self.state.password.clear();
                self.state.show_password = false;
                self.state.layer = Layer::Letters;
                self.open(Screen::WlanAdd);
            }
            Action::TypeInto(field) => {
                let a = self.state.adding.as_mut().expect("the fields are on the page that adds a network");
                if a.field != field {
                    a.field = field;
                    self.refresh();
                }
            }
            Action::ChooseSecurity => {
                self.state.adding.as_mut().expect("the protection is on the page that adds a network").choosing = true;
                // The page draws the row held down while its list is open.
                self.row_press = None;
                self.row_art = None;
                self.refresh();
            }
            Action::PickSecurity(security) => {
                let a = self.state.adding.as_mut().expect("the protections open on the page that adds a network");
                a.security = security;
                a.choosing = false;
                // With no password to type, the keyboard types the name.
                if !security.password() {
                    a.field = Field::Name;
                }
                self.refresh();
            }
            Action::CloseChoices => {
                self.state.adding.as_mut().expect("the protections open on the page that adds a network").choosing = false;
                self.refresh();
            }
            // Asking takes a network, which the WLAN page joins.
            Action::CheckUpdate => {
                if !self.state.online() {
                    self.open(Screen::Wlan);
                    return self.arrive_at(Screen::Wlan);
                }
                if self.state.check != Check::Asking {
                    self.state.check = Check::Asking;
                    self.refresh();
                    return vec![Effect::CheckUpdate];
                }
            }
            // The package goes to internal storage, which the decrypt page
            // opens, over a network the WLAN page joins.
            Action::Download => {
                let release = self.state.newest().expect("the download is offered for the newest system").clone();
                if !self.state.data.storage_open() {
                    self.open(Screen::Decrypt);
                    return self.arrive_at(Screen::Decrypt);
                }
                if !self.state.online() {
                    self.open(Screen::Wlan);
                    return self.arrive_at(Screen::Wlan);
                }
                if !self.state.downloading() {
                    self.state.download = Some(DownloadJob { progress: None, rate: 0, outcome: None, stopping: false });
                    self.refresh();
                    return vec![Effect::Download(release)];
                }
            }
            Action::StopDownload => {
                let job = self.state.download.as_mut().expect("only a download under way is stopped");
                if job.outcome.is_none() && !job.stopping {
                    job.stopping = true;
                    self.refresh();
                    return vec![Effect::StopDownload];
                }
            }
            Action::InstallDownloaded => {
                let name = self.state.newest().expect("the package installed is the newest system's").name.clone();
                let Have::Whole(size) = self.state.have else { unreachable!("only a whole package is offered to install") };
                return self.install_file(Place::Storage, format!("{DOWNLOADS}/{name}"), size, now);
            }
            // Asking takes a network, which the WLAN page joins.
            Action::CheckSkyward => {
                if !self.state.online() {
                    self.open(Screen::Wlan);
                    return self.arrive_at(Screen::Wlan);
                }
                if self.state.skyward_check != SkywardCheck::Asking {
                    self.state.skyward_check = SkywardCheck::Asking;
                    self.refresh();
                    return vec![Effect::CheckSkyward];
                }
            }
            // The build goes into the recovery partitions an install may
            // write too, so one waits for the other.
            Action::UpdateSkyward => {
                let build = self.state.skyward_newest().and_then(|n| n.build.clone()).expect("the update is offered for the newest release's build");
                if !self.state.online() {
                    self.open(Screen::Wlan);
                    return self.arrive_at(Screen::Wlan);
                }
                if !matches!(self.state.install, Install::Idle | Install::Finished { .. }) {
                    self.say(l.pick(INSTALL_UNFINISHED), now);
                    return Vec::new();
                }
                if !self.state.updating_skyward() {
                    self.state.skyward_job = Some(SkywardJob { stage: None, rate: 0, outcome: None, stopping: false });
                    self.refresh();
                    return vec![Effect::UpdateSkyward(build)];
                }
            }
            // Only the download stops: writing, once begun, goes on to its
            // end.
            Action::StopSkywardUpdate => {
                let job = self.state.skyward_job.as_mut().expect("only an update under way is stopped");
                if job.outcome.is_none() && !job.stopping && !matches!(job.stage, Some(SkywardStage::Write { .. })) {
                    job.stopping = true;
                    self.refresh();
                    return vec![Effect::StopSkywardUpdate];
                }
            }
            Action::ModuleOpen(k) => {
                self.state.module_at = Some(k);
                return self.act(Action::Open(Screen::ModuleInfo), now);
            }
            Action::ModuleToggle(k) => {
                if let Some(Ok(list)) = &self.state.modules {
                    if let Some(m) = list.get(k) {
                        return vec![Effect::ModuleSwitch(m.id.clone(), !m.enabled)];
                    }
                }
            }
            // 选 KMI 列表里这个位置的 KMI 来写。
            Action::KernelSuKmi(at) => {
                self.set_kernel_su_kmi(at);
                return self.back(now);
            }
            // 用 KMI 自带的内置模块，不用本地选的。
            Action::KernelSuModuleBuiltIn => {
                self.state.kernel_su_ko = None;
                self.refresh();
            }
            // 把备份的 KernelSU 原厂 boot 写回去。
            Action::RestoreKernelSu => {
                if self.state.data != Data::Open {
                    self.say(l.pick(texts::kernel_su::NO_DATA), now);
                } else if self.state.kernel_su_job.as_ref().is_some_and(|j| j.outcome.is_none()) {
                    self.say(l.pick(texts::kernel_su::BUSY), now);
                } else {
                    self.kernel_su_started();
                    return vec![Effect::RestoreKernelSu];
                }
            }
            // 把备份的 Magisk 原厂 boot 写回去。
            Action::RestoreMagisk => {
                if self.state.data != Data::Open {
                    self.say(l.pick(texts::magisk::BUSY), now);
                } else if self.state.magisk_job.as_ref().is_some_and(|j| j.outcome.is_none()) {
                    self.say(l.pick(texts::magisk::BUSY), now);
                } else {
                    self.magisk_started();
                    return vec![Effect::RestoreMagisk];
                }
            }
            // 选哪个 Root 在安装后修补新槽，或不修补。
            Action::SetAutoRoot(root) => {
                self.state.auto_root = root;
                self.refresh();
            }
            Action::ModuleRemove(k) => {
                if let Some(Ok(list)) = &self.state.modules {
                    if k < list.len() {
                        self.state.module_confirm = Some(k);
                        self.refresh();
                    }
                }
            }
            Action::InstallAsModule => {
                if self.state.file.is_some() {
                    return vec![Effect::ModuleInstall(self.entry_path())];
                }
            }
            Action::ReadPartitions => return vec![Effect::ReadPartitions],
            Action::PickDump(k) => {
                self.state.dump_pick = if self.state.dump_pick == Some(k) { None } else { Some(k) };
                self.refresh();
            }
            // 导出到「存放位置」选的那个地方：内部存储或 U 盘。那个地方读不到
            // 就什么都不写（2026-11-20）。
            Action::DumpNow => {
                let Some(name) = self.dumped_name() else { return Vec::new() };
                let place = self.state.backup_to;
                if !self.state.place_open(place) {
                    self.say(l.among("这个位置现在读不到", "這個位置現在讀不到", "That place cannot be read just now"), now);
                    return Vec::new();
                }
                let stamp = now / 1000;
                let top = match place {
                    Place::Storage => "/storage/emulated/0",
                    Place::UsbDrive => USB_DRIVE,
                };
                let path = std::path::PathBuf::from(format!("{top}/{IMAGE_FOLDER}/{name}-{stamp}.img"));
                return vec![Effect::DumpImage { name, path }];
            }
            // 录屏页：开录、停录、暂停，和改分辨率/画质/帧率/容器。
            Action::Record => return self.record_toggle(now),
            Action::RecordSetting(which) => return self.record_cycle(which, now),
            Action::RecordStart => return vec![Effect::RecordStart],
            Action::RecordStop => return vec![Effect::RecordStop],
            Action::RecordPause(on) => {
                let r = &mut self.state.record;
                if r.on {
                    if on && !r.paused {
                        r.paused = true;
                        r.paused_at = now;
                    } else if !on && r.paused {
                        r.held += now.saturating_sub(r.paused_at);
                        r.paused = false;
                    }
                    self.dirty = true;
                    self.refresh();
                }
                return vec![Effect::RecordPause(on)];
            }
            // 镜像页：再读一遍、选中一份、选这一滑动做什么。
            Action::ImageRefresh => {
                let (storage, usb) = self.image_places();
                return vec![Effect::FindImages { storage, usb }];
            }
            Action::ImagePick(k) => {
                self.state.image_pick = Some(k);
                self.state.confirm = 0.0;
                self.refresh();
            }
            Action::ImageAction(what) => {
                if self.state.image_action != what {
                    self.state.image_action = what;
                    self.state.confirm = 0.0;
                    self.refresh();
                }
            }
            Action::SysAppToggle(i) => {
                let package = match &self.state.sys_apps {
                    Some(list) => list.get(i).map(|a| a.package.clone()),
                    None => None,
                };
                if let Some(package) = package {
                    let now_disabled = match self.state.app_state_queued.get(&package) {
                        Some(&d) => d,
                        None => self.state.app_disabled.as_ref().and_then(|m| m.get(&package)).copied().unwrap_or(false),
                    };
                    return vec![Effect::QueueAppState { package, disable: !now_disabled }];
                }
            }
            Action::SysAppOpen(k) => {
                let Some(list) = &self.state.sys_apps else { return Vec::new() };
                if list.get(k).is_none() {
                    return Vec::new();
                }
                self.state.app_at = None;
                self.state.sys_at = Some(k);
                return self.act(Action::Open(Screen::DataAppInfo), now);
            }
            Action::SysAppExport(k) => {
                let Some(a) = self.state.sys_apps.as_ref().and_then(|l| l.get(k)) else { return Vec::new() };
                return vec![Effect::ExportApk { from: a.dir.clone(), name: a.package.clone() }];
            }
            Action::SysAppDisable(k) => {
                let Some(a) = self.state.sys_apps.as_ref().and_then(|l| l.get(k)) else { return Vec::new() };
                self.state.app_state_queued.insert(a.package.clone(), true);
                return vec![Effect::QueueAppState { package: a.package.clone(), disable: true }];
            }
            Action::SysAppEnable(k) => {
                let Some(a) = self.state.sys_apps.as_ref().and_then(|l| l.get(k)) else { return Vec::new() };
                self.state.app_state_queued.insert(a.package.clone(), false);
                return vec![Effect::QueueAppState { package: a.package.clone(), disable: false }];
            }
            Action::StoppedEnable(k) => {
                let Some(map) = &self.state.app_disabled else { return Vec::new() };
                let stopped: Vec<String> = map.iter().filter(|(_, off)| **off).map(|(p, _)| p.clone()).collect();
                let Some(package) = stopped.get(k).cloned() else { return Vec::new() };
                self.state.app_state_queued.insert(package.clone(), false);
                return vec![Effect::QueueAppState { package, disable: false }];
            }
            Action::DataAppOpen(k) => {
                self.state.app_at = Some(k);
                self.state.sys_at = None; // 避免复用上次系统详情
                return self.act(Action::Open(Screen::DataAppInfo), now);
            }
            Action::DataAppRemove(k) => {
                if let Some(Ok(list)) = &self.state.apps
                    && list.get(k).is_some()
                {
                    self.state.app_confirm = Some(k);
                    self.refresh();
                }
            }
            // act() 开头已把 Ime* 派发给 ime_action，这里只为穷尽。
            Action::ImeToggle | Action::ImePick(_) | Action::ImePage(_) => {}
            Action::Unavailable(text) => self.say(text, now),
        }
        Vec::new()
    }

    /// The text the keyboard types into on this page.
    pub(super) fn typing(&mut self) -> &mut String {
        match self.screen() {
            Screen::Search => &mut self.state.search,
            Screen::Fetch => &mut self.state.fetch_url,
            Screen::Decrypt => &mut self.state.code,
            Screen::Rename => &mut self.state.new_name,
            Screen::WlanPassword => &mut self.state.password,
            Screen::WlanAdd => {
                let a = self.state.adding.as_mut().expect("the page adds a network");
                match a.field {
                    Field::Name => &mut a.name,
                    Field::Password => &mut self.state.password,
                }
            }
            s => panic!("{s:?} has no text field"),
        }
    }

    /// A key of the on-screen keyboard. A capital lasts one letter; return
    /// opens the first result of a search, and runs a terminal's command.
    fn type_key(&mut self, cap: Cap, now: u64) -> Vec<Effect> {
        let (l, layer) = (self.state.lang, self.state.layer);
        match cap {
            Cap::Char(ch) => {
                let shifted = self.state.layer == Layer::Shifted;
                self.typing().push(if shifted { ch.to_ascii_uppercase() } else { ch });
                self.edits += 1;
                if shifted {
                    self.state.layer = Layer::Letters;
                }
            }
            Cap::Space => {
                self.typing().push(' ');
                self.edits += 1;
            }
            Cap::Backspace => {
                self.typing().pop();
                self.edits += 1;
            }
            Cap::Shift => {
                self.state.layer = if self.state.layer == Layer::Shifted { Layer::Letters } else { Layer::Shifted };
            }
            Cap::Show(layer) => self.state.layer = layer,
            Cap::Enter => match self.screen() {
                Screen::Search => {
                    if let Some(first) = search::find_on(&self.state.search, l, |screen| self.state.offers(screen)).first() {
                        return self.act(Action::Open(first.screen), now);
                    }
                }
                Screen::Fetch if self.fetching() => return self.act(Action::FetchStop, now),
                Screen::Fetch => return self.act(Action::FetchStart, now),
                Screen::Decrypt if self.state.code.is_empty() => self.say(l.pick(texts::toast::ENTER_LOCK), now),
                Screen::Decrypt => {
                    let code = std::mem::take(&mut self.state.code);
                    return self.unlock(code);
                }
                // A name the folder cannot take is turned down here, in
                // the user's words; an unchanged one leaves the page.
                Screen::Rename => {
                    let name = self.state.new_name.clone();
                    let current = &self.state.file.as_ref().expect("the file page shows an entry").name;
                    let taken = self.state.files.entries.as_ref().is_ok_and(|entries| entries.iter().any(|e| e.name == name));
                    match name.as_str() {
                        "" => self.say(l.pick(texts::toast::ENTER_NAME), now),
                        "." | ".." => self.say(l.pick(texts::toast::NAME_DOTS), now),
                        _ if name.contains('/') => self.say(l.pick(texts::toast::NAME_SLASH), now),
                        _ if name == *current => return self.back(now),
                        _ if taken => self.say_taken(now),
                        _ => return vec![Effect::Rename { path: self.entry_path(), name }],
                    }
                }
                // A password the network's protection cannot take is turned
                // down here; one it can goes, and the WLAN page shows how
                // joining goes.
                Screen::WlanPassword => {
                    let network = self.state.joining.clone().expect("the password page is for a network");
                    match refused(l, network.security, &self.state.password) {
                        Some(why) => self.say(why, now),
                        None => {
                            let password = Secret(std::mem::take(&mut self.state.password));
                            let mut fx = self.back(now);
                            fx.push(Effect::JoinWlan { ssid: network.ssid, name: network.name, security: network.security, password });
                            return fx;
                        }
                    }
                }
                // So is a name no network can have; the keyboard then types
                // into the field turned down.
                Screen::WlanAdd => {
                    let a = self.state.adding.as_mut().expect("the page adds a network");
                    let (field, why) = match a.name.len() {
                        0 => (Field::Name, Some(l.pick(texts::toast::ENTER_NETWORK_NAME).to_string())),
                        n if n > SSID_MAX => (Field::Name, Some(texts::toast::network_name_long(l, SSID_MAX))),
                        _ if a.security.password() => (Field::Password, refused(l, a.security, &self.state.password).map(str::to_string)),
                        _ => (Field::Name, None),
                    };
                    match why {
                        Some(why) => {
                            if a.field != field {
                                a.field = field;
                                self.refresh();
                            }
                            self.say(&why, now)
                        }
                        None => {
                            let (name, security) = (a.name.clone(), a.security);
                            let password = match security.password() {
                                true => Secret(std::mem::take(&mut self.state.password)),
                                false => Secret::default(),
                            };
                            let mut fx = self.back(now);
                            fx.push(Effect::JoinWlan { ssid: name.clone().into_bytes(), name, security, password });
                            return fx;
                        }
                    }
                }
                other => unreachable!("{other:?} shows no keyboard"),
            },
        }
        // What is typed shows above the keyboard, which stays as it was
        // while its keys do.
        if matches!(cap, Cap::Char(_) | Cap::Space | Cap::Backspace) && self.state.layer == layer {
            let t = self.theme();
            self.refresh_rows(0, (t.m.h as f32 - widgets::keyboard_height(&t)).floor() as u32);
        } else {
            self.refresh();
        }
        Vec::new()
    }

    /// 在线版本不比装着的版本新（含相同）时为真：只升不降，写入被拦下。
    fn root_would_downgrade(&self, magisk: bool) -> bool {
        let (installed, online) = if magisk {
            (self.state.magisk.as_ref().and_then(|r| r.as_ref().ok()).and_then(|st| st.version.clone()), self.state.latest_magisk.clone())
        } else {
            (self.state.kernel_su.as_ref().and_then(|r| r.as_ref().ok()).and_then(|st| st.version.clone()), self.state.latest_kernelsu.clone())
        };
        matches!(is_newer(installed.as_deref(), online.as_deref()), Some(false))
    }

    /// 手指把滑块从底滑回左端（没滑完）：对正在写的 Root 就是取消。
    pub(super) fn unconfirmed(&mut self, which: Confirm, now: u64) -> Vec<Effect> {
        let l = self.state.lang;
        let running = |job: Option<&KernelSuJob>| job.is_some_and(|j| j.outcome.is_none());
        match which {
            Confirm::KernelSu if running(self.state.kernel_su_job.as_ref()) => {
                self.say(l.among("已取消", "已取消", "Cancelled"), now);
                vec![Effect::CancelRoot { magisk: false }]
            }
            Confirm::Magisk if running(self.state.magisk_job.as_ref()) => {
                self.say(l.among("已取消", "已取消", "Cancelled"), now);
                vec![Effect::CancelRoot { magisk: true }]
            }
            _ => Vec::new(),
        }
    }

    /// What a swipe-to-confirm control slid to its end does.
    pub(super) fn confirmed(&mut self, which: Confirm, now: u64) -> Vec<Effect> {
        let (l, mut fx) = (self.state.lang, Vec::new());
        match which {
            Confirm::KernelSu => {
                if self.state.data != Data::Open {
                    self.say(l.pick(texts::kernel_su::NO_DATA), now);
                } else if self.state.kernel_su_job.as_ref().is_some_and(|j| j.outcome.is_none()) {
                    self.say(l.pick(texts::kernel_su::BUSY), now);
                } else if self.state.kernel_su.as_ref().and_then(|r| r.as_ref().ok()).is_some_and(|st| !st.unlocked) {
                    self.say(l.pick(texts::kernel_su::LOCKED), now);
                } else if self.root_would_downgrade(false) {
                    self.say(l.among("已是最新，不降级", "已是最新，不降級", "Already the newest; not downgraded"), now);
                } else {
                    let kmi = self.kernel_su_kmi().map(|row| row.id.clone()).unwrap_or_default();
                    let module = self.state.kernel_su_ko.take();
                    self.kernel_su_started();
                    self.state.confirm = 1.0;
                    fx.push(Effect::InstallKernelSu { kmi, module });
                }
            }
            Confirm::Magisk => {
                if self.state.data != Data::Open {
                    self.say(l.pick(texts::kernel_su::NO_DATA), now);
                } else if self.state.magisk_job.as_ref().is_some_and(|j| j.outcome.is_none()) {
                    self.say(l.pick(texts::magisk::BUSY), now);
                } else if self.state.magisk.as_ref().and_then(|r| r.as_ref().ok()).is_some_and(|st| !st.unlocked) {
                    self.say(l.pick(texts::kernel_su::LOCKED), now);
                } else if self.root_would_downgrade(true) {
                    self.say(l.among("已是最新，不降级", "已是最新，不降級", "Already the newest; not downgraded"), now);
                } else {
                    self.magisk_started();
                    self.state.confirm = 1.0;
                    fx.push(Effect::InstallMagisk);
                }
            }
            Confirm::Reboot => fx.push(Effect::Reboot(TARGETS[self.state.reboot])),
            Confirm::Wipe => {
                let chosen: Vec<Wipe> = WIPES.iter().zip(self.state.wipe).filter(|(_, on)| *on).map(|(&w, _)| w).collect();
                match chosen.is_empty() {
                    true => self.say(l.pick(texts::toast::CHOOSE_WIPE), now),
                    false => fx.push(Effect::Wipe(chosen)),
                }
            }
            Confirm::Install | Confirm::InstallWipe => {
                if let Install::Confirming { version, .. } = &self.state.install {
                    self.state.install = Install::Updating { version: version.clone(), stage: None, overwriting: false };
                    fx.push(Effect::Install);
                    self.refresh();
                }
            }
            Confirm::RunScript => {
                if self.state.install == Install::ConfirmingScript {
                    self.state.install = Install::Scripting { stage: None, running: false };
                    fx.push(Effect::Install);
                    self.refresh();
                }
            }
            Confirm::Backup => {
                let s = &self.state;
                let refused = if !s.backup.contains(&true) {
                    Some(texts::toast::CHOOSE_BACKUP)
                } else if (s.backup[DATA_PART] || s.backup[MEDIA_PART]) && s.data != Data::Open {
                    Some(texts::toast::DECRYPT_TO_BACK_UP)
                } else if s.place_open(s.backup_to) {
                    None
                } else {
                    Some(match (s.backup_to, &s.usb_drive) {
                        (Place::Storage, _) if s.data == Data::Erased => DATA_ERASED,
                        (Place::Storage, _) => DECRYPT_FIRST,
                        (Place::UsbDrive, Some(UsbDrive::Unreadable(_))) => USB_DRIVE_UNREADABLE,
                        (Place::UsbDrive, _) => USB_DRIVE_WANTED,
                    })
                };
                let backup = Effect::Backup { parts: s.backup, place: s.backup_to, compress: s.compress, verify: s.verify };
                match refused {
                    Some(why) => self.say(l.pick(why), now),
                    None => fx.push(backup),
                }
            }
            Confirm::Restore => {
                let (entry, parts) = self.state.restore.as_ref().expect("the restore page shows a backup");
                let restore = Effect::Restore { place: entry.place, name: entry.name.clone(), parts: *parts };
                // The files of the data partition and of internal storage go
                // back into a data partition that is open: one erased is
                // made again by the system, as it next starts.
                let files = parts[DATA_PART] || parts[MEDIA_PART];
                if !parts.contains(&true) {
                    self.say(l.pick(texts::toast::CHOOSE_RESTORE), now);
                } else if files && self.state.data == Data::Erased {
                    self.say(l.pick(texts::toast::RESTORE_ONCE_MADE), now);
                } else if files && self.state.data != Data::Open {
                    self.say(l.pick(texts::toast::DECRYPT_TO_RESTORE), now);
                } else {
                    fx.push(restore);
                }
            }
            Confirm::DeleteBackup => {
                let (entry, _) = self.state.restore.as_ref().expect("the restore page shows a backup");
                fx.push(Effect::DeleteBackup { place: entry.place, name: entry.name.clone() });
            }
            Confirm::Slot => match (&self.state.boot_slots, self.state.next_slot) {
                (Some(Ok(slots)), Some(pick)) if pick != slots.active => fx.push(Effect::SetSlot(pick)),
                (Some(Ok(slots)), _) => self.say(&texts::toast::slot_already_next(l, slots.active.letter()), now),
                _ => self.say(l.pick(texts::slot::UNREADABLE), now),
            },
            Confirm::FactoryReset => fx.push(Effect::FactoryReset),
            Confirm::Merge => {
                if self.state.update == Standing::Waiting {
                    self.state.update = Standing::Merging(0.0);
                    self.refresh();
                    fx.push(Effect::Merge);
                }
            }
            Confirm::DeleteEntry => fx.push(Effect::Delete(self.entry_path())),
            // The partition has to be open; whether its users have unlocked
            // their own files makes no difference.
            Confirm::Relabel => match self.state.data {
                Data::Open | Data::Locked { .. } => fx.push(Effect::Relabel),
                Data::Opening => self.say(l.pick(DATA_OPENING), now),
                Data::Erased => self.say(l.pick(DATA_ERASED), now),
                Data::Closed | Data::Failed(_) => self.say(l.pick(texts::toast::OPEN_DATA_FIRST), now),
            },
            // The data partition is reached through its own key whether or
            // not it is open, but not while it is being opened or erased.
            Confirm::Filesystem => {
                let row = self.fs_row().expect("the page of a partition shows one that was read");
                let data = row.name == DATA_PARTITION;
                match (&self.state.fs_action, &self.state.data) {
                    (_, Data::Opening) if data => self.say(l.pick(DATA_OPENING), now),
                    (FsAction::Repair, Data::Erased) if data => self.say(l.pick(DATA_ERASED), now),
                    (action, _) => fx.push(Effect::Filesystem { name: row.name.clone(), action: action.clone() }),
                }
            }
            Confirm::Flash => {
                if let Install::Choosing(choice) = &self.state.install {
                    let FlashTarget { name, place } = choice.partitions[choice.partition].clone();
                    fx.push(Effect::Flash { partition: name.clone(), place, pick: choice.pick });
                    self.state.install = Install::Flashing { partition: name, stage: None };
                    self.refresh();
                }
            }
            Confirm::SwitchSystem => {
                if let (Some(Ok(systems)), Some(pick)) = (&self.state.systems, self.state.system_pick)
                    && pick != starting(systems)
                {
                    fx.push(Effect::SwitchSystem(pick));
                    self.state.systems_work = Some(SystemsWork::Switching(pick));
                    self.state.system_pick = None;
                    self.refresh();
                }
            }
            Confirm::RemoveSystem => {
                fx.push(Effect::RemoveSystem);
                self.state.systems_work = Some(SystemsWork::Removing);
                self.state.asking_delete = false;
                self.state.system_pick = None;
                self.refresh();
            }
            Confirm::InstallSystem => {
                if let Install::SystemChoosing(choice) = &self.state.install {
                    fx.push(Effect::InstallSystem { size: choice.sizes[choice.size] });
                    self.state.install = Install::Systeming { name: choice.name.clone(), stage: None };
                    self.refresh();
                }
            }
            Confirm::DeleteModule => {
                if let Some(k) = self.state.module_confirm.take() {
                    if let Some(Ok(list)) = &self.state.modules {
                        if let Some(m) = list.get(k) {
                            fx.push(Effect::ModuleRemove(m.id.clone(), !m.removing));
                            self.refresh();
                        }
                    }
                }
            }
            // 页底那一滑动，问的时候写回选中的那份 vbmeta。
            Confirm::VbmetaRestore => match (self.vbmeta_picked().map(|c| (c.place, c.name.clone())), true) {
                (Some((place, name)), _) if self.state.place_open(place) => fx.push(Effect::RestoreVbmeta { place, name }),
                (Some(_), _) => self.say(l.among("这个位置现在读不到", "這個位置現在讀不到", "That place cannot be read just now"), now),
                (None, _) => self.say(l.among("先选一份副本", "先選一份備份", "Choose a copy first"), now),
            },
            // 不问的时候，页底那一滑动把两个开关一起写回。
            Confirm::Avb => {
                if let Some((verity, verification)) = self.state.avb_pending.take() {
                    fx.push(Effect::AvbSet(verity, verification));
                }
            }
            Confirm::ImageRestore => {
                let place = self.state.backup_to;
                let chosen = self.image_chosen().map(|c| (c.file.clone(), c.partition.clone(), c.sha256.clone()));
                match chosen {
                    Some(_) if !self.state.place_open(place) => {
                        self.say(l.among("存放镜像的位置现在读不到", "存放映像檔的位置現在讀不到", "The images cannot be read there just now"), now)
                    }
                    Some((file, partition, sha256)) => fx.push(Effect::RestoreImage { place, file, partition, sha256 }),
                    None => self.say(l.among("先选一份镜像", "先選一份映像檔", "Choose an image first"), now),
                }
            }
            Confirm::ImageDelete => {
                let place = self.state.backup_to;
                let chosen = self.image_chosen().map(|c| c.file.clone());
                match chosen {
                    Some(_) if !self.state.place_open(place) => {
                        self.say(l.among("存放镜像的位置现在读不到", "存放映像檔的位置現在讀不到", "The images cannot be read there just now"), now)
                    }
                    Some(file) => fx.push(Effect::DeleteImageBackup { place, file }),
                    None => self.say(l.among("先选一份镜像", "先選一份映像檔", "Choose an image first"), now),
                }
            }
            Confirm::DeleteApp => {
                if let Some(k) = self.state.app_confirm.take() {
                    if let Some(Ok(list)) = &self.state.apps {
                        if let Some(a) = list.get(k) {
                            fx.push(Effect::DataAppRemove(a.package.clone(), a.dir.clone()));
                            self.refresh();
                        }
                    }
                }
            }
        }
        fx
    }

    pub(super) fn record_toggle(&mut self, now: u64) -> Vec<Effect> {
        if self.state.record.on {
            return vec![Effect::RecordStop];
        }
        if !self.state.place_open(Place::Storage) {
            let text = self.state.lang.among("录屏写在内部存储里：先完成「解密」。", "錄影寫在內部儲存裡：先完成「解密」。", "Recordings go to internal storage: unlock it first.");
            self.say(text, now);
            return Vec::new();
        }
        vec![Effect::RecordStart]
    }

    /// 胶囊上的红点按一下：这一段停在这里，或者接着录。停着的这段时间不算
    /// 进已录时长，写进文件的时间轴也不留空档。
    pub(super) fn record_paused(&mut self, now: u64) -> Vec<Effect> {
        let r = &mut self.state.record;
        if !r.on {
            return Vec::new();
        }
        if r.paused {
            r.held += now.saturating_sub(r.paused_at);
            r.paused = false;
        } else {
            r.paused = true;
            r.paused_at = now;
        }
        let paused = r.paused;
        self.dirty = true;
        self.refresh();
        vec![Effect::RecordPause(paused), Effect::Haptic]
    }

    /// 换录屏的那一档：点一下下一档，转一圈回到第一档。正在录的时候不让改 ——
    /// 画面大小一变，编码线程与写进去的文件头就都得重来。
    fn record_cycle(&mut self, which: RecordSetting, now: u64) -> Vec<Effect> {
        if self.state.record.on {
            let text = self.state.lang.among("正在录制：停下这一段再改。", "正在錄影：停下這一段再改。", "Recording: stop this take before changing it.");
            self.say(text, now);
            return Vec::new();
        }
        let r = &mut self.state.record;
        match which {
            RecordSetting::Scale => r.scale = (r.scale + 1) % crate::record::SCALES.len(),
            RecordSetting::Quality => r.quality = (r.quality + 1) % crate::record::QUALITIES.len(),
            RecordSetting::Fps => r.fps = (r.fps + 1) % crate::record::RATES.len(),
            RecordSetting::Format => r.format = (r.format + 1) % 2,
        }
        self.dirty = true;
        self.refresh();
        Vec::new()
    }

    /// 录屏开始了：页面与状态栏记下这一段。
    pub fn record_started(&mut self, file: String, spec: String, now: u64) {
        let chosen = (self.state.record.scale, self.state.record.quality, self.state.record.fps, self.state.record.format);
        self.state.record = Record {
            on: true,
            since: now,
            file,
            spec,
            elapsed: "0:00".into(),
            frames: 0,
            scale: chosen.0,
            quality: chosen.1,
            fps: chosen.2,
            format: chosen.3,
            // 上一段把胶囊拖到哪儿，这一段还从那儿开始。
            pill: self.state.record.pill,
            paused: false,
            paused_at: 0,
            held: 0,
        };
        self.dirty = true;
        self.refresh();
    }

    /// 录屏没能开始，为什么。
    pub fn record_failed(&mut self, why: &str, now: u64) {
        self.state.record.on = false;
        let text = format!("{}{}", self.state.lang.among("录屏没有开始：", "錄影沒有開始：", "Recording did not start: "), why);
        self.say(&text, now);
        self.dirty = true;
        self.refresh();
    }

    /// 录屏停了，文件收好了。暂停的那笔账一并清掉：下一段从头算，胶囊上也
    /// 不再挂着「已暂停」。
    pub fn record_stopped(&mut self, file: &str, secs: u64, now: u64) {
        self.state.record.on = false;
        self.state.record.elapsed.clear();
        self.state.record.paused = false;
        self.state.record.paused_at = 0;
        self.state.record.held = 0;
        let text = format!(
            "{}{}{}{}{}",
            self.state.lang.among("已保存：", "已儲存：", "Saved: "),
            file,
            self.state.lang.among("（", "（", " ("),
            secs,
            self.state.lang.among(" 秒）", " 秒）", " s)"),
        );
        self.say(&text, now);
        self.dirty = true;
        self.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::*;

    #[test]
    fn search_finds_by_pinyin_typed_on_its_own_keyboard() {
        let (f, i) = (fonts(), info());
        let mut app = opened(Screen::Search, &f, &i);
        type_text(&mut app, &f, &i, "bf");
        assert_eq!(app.state.search, "bf");
        let opens: Vec<Action> = app.frame(&f, &i).hits.iter().map(|h| h.action).filter(|a| matches!(a, Action::Open(_))).collect();
        assert_eq!(opens, [Action::Open(Screen::Backup)]);
        tap(&mut app, &f, &i, Action::Type(Cap::Backspace));
        assert_eq!(app.state.search, "b");
        tap(&mut app, &f, &i, Action::ClearSearch);
        assert_eq!(app.state.search, "");
        type_text(&mut app, &f, &i, "xpsj");
        tap(&mut app, &f, &i, Action::Type(Cap::Enter));
        assert_eq!(app.screen(), Screen::ScreenOff, "return opens the first result");
        app.key(Key::Back, 0);
        assert_eq!(app.screen(), Screen::Search);
    }

    #[test]
    fn shift_makes_one_capital_and_the_layers_switch() {
        let (f, i) = (fonts(), info());
        let mut app = opened(Screen::Search, &f, &i);
        tap(&mut app, &f, &i, Action::Type(Cap::Shift));
        type_text(&mut app, &f, &i, "ab");
        assert_eq!(app.state.search, "Ab");
        tap(&mut app, &f, &i, Action::Type(Cap::Show(Layer::Digits)));
        type_text(&mut app, &f, &i, "1");
        tap(&mut app, &f, &i, Action::Type(Cap::Show(Layer::Symbols)));
        type_text(&mut app, &f, &i, "|");
        tap(&mut app, &f, &i, Action::Type(Cap::Space));
        assert_eq!(app.state.search, "Ab1| ");
        tap(&mut app, &f, &i, Action::Type(Cap::Show(Layer::Letters)));
        assert_eq!(app.state.layer, Layer::Letters);
    }

    #[test]
    fn a_key_shows_held_down_while_touched() {
        let (f, i) = (fonts(), info());
        let mut app = opened(Screen::Search, &f, &i);
        let (x, y) = spot(&mut app, &f, &i, Action::Type(Cap::Char('q')));
        app.touch(Touch::Down(x, y), &f, 0);
        assert_eq!(app.state.key_held(), Some(Cap::Char('q')));
        app.touch(Touch::Up, &f, 0);
        assert_eq!(app.state.held, None);
        assert_eq!(app.state.search, "q");
    }
}
