//! What the pages say, in every language they speak: each language's file
//! in `locales`, as the build script writes it out. A table there is a
//! module here; a text that names no value is a constant holding it in
//! every language, for [`Lang::pick`](crate::lang::Lang::pick) to choose
//! from, and one that names values in braces is a function that writes it
//! with them.

// 生成文案里有些常量暂时没有页面引用（如未接页的 root/vbmeta 文案），
// 由 dead_code 放过，免得 clippy -D warnings 因它们失败。
#![allow(dead_code)]

include!(concat!(env!("OUT_DIR"), "/texts.rs"));
