//! 非 macOS 平台的空实现：保持调用方代码一致。

#![allow(dead_code)]

use futures::channel::mpsc::UnboundedSender;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayMsg {
    Toggle,
    Select(usize),
    CheckUpdate,
    Show,
    Quit,
    Resync,
}

pub struct TrayModel {
    pub names: Vec<String>,
    pub selected: usize,
    pub toggle_label: String,
    pub toggle_enabled: bool,
}

pub fn attach(_: UnboundedSender<TrayMsg>) {}

pub fn install() {}

pub fn shutdown() {}

pub fn sync(_: &TrayModel) {}

pub fn unhide_app() {}
