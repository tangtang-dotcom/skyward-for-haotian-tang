use super::*;

impl App {
    /// 这个屏有没有文本输入框（拼音条只在有输入框的屏接键）。
    pub(super) fn text_context(&self) -> bool {
        match self.screen() {
            Screen::Search | Screen::Rename | Screen::WlanPassword | Screen::Fetch => true,
            Screen::WlanAdd => self.state.adding.is_some(),
            Screen::Editor => self.state.editor.is_some(),
            Screen::Terminal => true,
            // 只有字母键盘被锁、且不在校验中，才走拼音；数字/图案锁不吃字母。
            Screen::Decrypt => matches!(self.state.data, Data::Locked { keys: Keys::Letters, checking: false, .. }),
            _ => false,
        }
    }

    /// 拼音条该画、也该接键。
    pub(super) fn ime_context(&self) -> bool {
        cfg!(feature = "pinyin-input") && self.text_context()
    }

    /// 把第 `index` 个候选写进输入框；没有候选就把拼写本身落下。
    pub(super) fn ime_commit(&mut self, index: usize) -> Vec<Effect> {
        if !self.ime_context() || self.state.ime.spelling.is_empty() {
            return Vec::new();
        }
        let text = self.state.ime.choose(index).unwrap_or_else(|| {
            let text = self.state.ime.spelling.clone();
            self.state.ime.clear();
            text
        });
        if self.screen() == Screen::Terminal {
            self.edits += 1;
            self.refresh();
            return match self.term.as_ref().filter(|term| term.running) {
                Some(_) => vec![Effect::TermInput(text.into_bytes())],
                None => Vec::new(),
            };
        }
        if self.screen() == Screen::Editor {
            if let Some(editor) = self.state.editor.as_mut() {
                for ch in text.chars() {
                    editor.insert(ch);
                }
            }
            self.edits += 1;
            self.refresh();
            return Vec::new();
        }
        self.typing().push_str(&text);
        self.edits += 1;
        self.refresh();
        Vec::new()
    }

    /// 拼音条上按下的是哪一格。返回要发出去的 Effect。
    // 相对 s17 改进：s17 返回 () 会把终端「点选候选 → TermInput」丢掉，
    // 这里改成返回 Vec<Effect> 并在 act() 里 `return self.ime_action(...)`。
    pub(super) fn ime_action(&mut self, action: Action) -> Vec<Effect> {
        if !self.ime_context() {
            return Vec::new();
        }
        match action {
            Action::ImeToggle => {
                let out = self.ime_commit(0); // 切走前先把拼写落下
                self.state.ime.enabled = !self.state.ime.enabled;
                if !self.state.ime.enabled {
                    self.state.ime.clear();
                }
                self.refresh();
                out
            }
            Action::ImePick(index) if index < self.state.ime.candidates.len() => self.ime_commit(index),
            Action::ImePage(next) => {
                let ime = &mut self.state.ime;
                let pages = ime.candidates.len().div_ceil(crate::ime::PER_PAGE).max(1);
                ime.page = if next { (ime.page + 1) % pages } else { (ime.page + pages - 1) % pages };
                self.refresh();
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// 一个键先给拼音条：字母进拼写、退格退一个、空格/回车选首字。
    /// 返回 true = 这个键已被拼音条吃掉，不再往输入框写字。
    pub(super) fn ime_key(&mut self, cap: Cap) -> bool {
        if !self.ime_context() || !self.state.ime.enabled {
            return false;
        }
        match cap {
            Cap::Char(ch) if ch.is_ascii_alphabetic() || ch == '\'' => {
                if self.state.ime.spelling.len() < 32 {
                    self.state.ime.spelling.push(ch.to_ascii_lowercase());
                    self.state.ime.update();
                }
                if self.state.layer == Layer::Shifted {
                    self.state.layer = Layer::Letters;
                }
                self.refresh();
                true
            }
            Cap::Backspace if !self.state.ime.spelling.is_empty() => {
                self.state.ime.spelling.pop();
                self.state.ime.update();
                self.refresh();
                true
            }
            Cap::Space | Cap::Enter if !self.state.ime.spelling.is_empty() => {
                self.ime_commit(0);
                true
            }
            Cap::Char(_) if !self.state.ime.spelling.is_empty() => {
                // 非字母键：先把拼的落下，这个键再照常走。
                self.ime_commit(0);
                false
            }
            _ => false,
        }
    }
}
