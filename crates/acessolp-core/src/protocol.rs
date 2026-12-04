use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct MonitorInfo {
    pub index: usize,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Serialize, Deserialize, Debug)]
pub enum ControlCommand {
    MouseMove { norm_x: i32, norm_y: i32, left_click: Option<bool> },
    KeyEvent { vk: u16, key_up: bool },
    SendCtrlAltDel,
    SelectMonitor { index: Option<usize> },
    SetViewOnly(bool),
}

#[derive(Serialize, Deserialize, Debug)]
pub enum HostEvent {
    MonitorList(Vec<MonitorInfo>),
    Status(String),
}

#[derive(Serialize, Deserialize, Debug)]
pub struct VideoFrameHeader {
    pub width: i32,
    pub height: i32,
    pub payload_len: u32,
}
