//! 中文输入：拼音解码器（AOSP pinyinime，Apache-2.0）与拼写状态机。
//! TODO(接入): 本移植先只保留 UI 需要的类型与状态机；词典/解码待接。

/// 一条候选：写进输入框的字，和它从拼音串里去掉的字节数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub text: String,
    pub consumed: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Composition {
    /// 键盘在拼拼音，而不是在打字母。
    pub enabled: bool,
    /// 打进来的字母，小写。
    pub spelling: String,
    /// 候选栏翻到第几页。
    pub page: usize,
    /// `spelling` 的候选。
    pub candidates: Vec<Candidate>,
}

impl Default for Composition {
    /// 默认关着：打开输入框先打英文，按一下「中/EN」才走拼音。键盘处处可用，
    /// 不能默认把字母收进拼写，否则密码、网址页会被拼音吃掉按键。
    fn default() -> Self {
        Composition { enabled: false, spelling: String::new(), page: 0, candidates: Vec::new() }
    }
}

impl Composition {
    pub fn update(&mut self) {
        self.candidates = candidates(&self.spelling);
        self.page = 0;
    }
    pub fn clear(&mut self) {
        self.spelling.clear();
        self.candidates.clear();
        self.page = 0;
    }
    pub fn choose(&mut self, index: usize) -> Option<String> {
        let candidate = self.candidates.get(index)?.clone();
        self.spelling.drain(..candidate.consumed.min(self.spelling.len()));
        self.spelling = self.spelling.trim_start_matches('\'').into();
        self.update();
        Some(candidate.text)
    }
}

/// 候选：UI 阶段没有词典，恒空。TODO(接入): 接 AOSP pinyinime。
pub fn candidates(_spelling: &str) -> Vec<Candidate> {
    Vec::new()
}

/// 打开词典：桩阶段恒 None（无原因可报）。TODO(接入): 接 AOSP pinyinime，报 TROUBLE。
pub fn prepare() -> Option<String> {
    None
}
