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
    /// Sincronização de área de transferência (Cliente -> Host)
    ClipboardText(String),
    /// Solicita envio/recebimento ou cancelamento de arquivo
    FileStart { transfer_id: u64, file_name: String, total_size: u64, is_upload: bool },
    FileChunk { transfer_id: u64, offset: u64, data: Vec<u8> },
    FileFinish { transfer_id: u64, expected_sha256: [u8; 32] },
    FileCancel { transfer_id: u64 },
    /// Atualiza o executável do agente remoto sem intervenção local
    TriggerSelfUpdate { download_url: String, expected_sha256: [u8; 32] },
}

#[derive(Serialize, Deserialize, Debug)]
pub enum HostEvent {
    MonitorList(Vec<MonitorInfo>),
    ClipboardText(String),
    FileAck { transfer_id: u64, verified: bool, message: String },
    Status(String),
}

#[derive(Serialize, Deserialize, Debug)]
pub struct VideoFrameHeader {
    pub width: i32,
    pub height: i32,
    pub payload_len: u32,
}
