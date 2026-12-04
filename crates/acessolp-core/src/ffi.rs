use crate::lan::LanDiscovery;
use crate::protocol::ControlCommand;
use crate::transport::connect_to_peer;
use once_cell::sync::Lazy;
use std::ffi::{CStr, CString};
use std::net::SocketAddr;
use std::os::raw::c_char;
use std::sync::Mutex;
use tokio::io::AsyncWriteExt;
use tokio::runtime::Runtime;

static RT: Lazy<Runtime> = Lazy::new(|| Runtime::new().expect("Falha ao criar runtime Tokio"));
static ACTIVE_CTRL_STREAM: Lazy<Mutex<Option<quinn::SendStream>>> = Lazy::new(|| Mutex::new(None));

/// Descobre computadores Online (LAN) por 1.5s e retorna JSON para o Flutter
#[no_mangle]
pub extern "C" fn acessolp_scan_lan_json() -> *mut c_char {
    let json = RT.block_on(async {
        let Ok(lan) = LanDiscovery::new() else { return "[]".to_string() };
        let Ok(mut rx) = lan.browse() else { return "[]".to_string() };
        let mut list = Vec::new();
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(1500);
        while let Ok(Some(peer)) = tokio::time::timeout_at(deadline, rx.recv()).await {
            list.push(serde_json::json!({
                "id": peer.device_id,
                "hostname": peer.hostname,
                "ip": peer.ip.to_string(),
                "port": peer.port,
                "version": peer.version,
            }));
        }
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string())
    });
    CString::new(json).unwrap().into_raw()
}

/// Conecta via QUIC + SPAKE2 (senha nunca trafega) e abre canal de controle
#[no_mangle]
pub extern "C" fn acessolp_connect(addr_ptr: *const c_char, pass_ptr: *const c_char) -> i32 {
    if addr_ptr.is_null() || pass_ptr.is_null() { return -1; }
    let addr_str = unsafe { CStr::from_ptr(addr_ptr).to_string_lossy() };
    let pass_str = unsafe { CStr::from_ptr(pass_ptr).to_string_lossy() };
    let Ok(addr): Result<SocketAddr, _> = addr_str.parse() else { return -2; };

    let res = RT.block_on(async move {
        let conn = connect_to_peer(addr, &pass_str).await?;
        let (send, _recv) = conn.open_bi().await?;
        *ACTIVE_CTRL_STREAM.lock().unwrap() = Some(send);
        Ok::<(), anyhow::Error>(())
    });

    if res.is_ok() { 0 } else { -3 }
}

/// Envia comando de controle (mouse, Ctrl+Alt+Del, monitor, view_only)
#[no_mangle]
pub extern "C" fn acessolp_send_cmd_json(cmd_json_ptr: *const c_char) -> i32 {
    if cmd_json_ptr.is_null() { return -1; }
    let raw = unsafe { CStr::from_ptr(cmd_json_ptr).to_string_lossy() };
    let cmd = match raw.as_ref() {
        "CAD" => ControlCommand::SendCtrlAltDel,
        "VIEW_ON" => ControlCommand::SetViewOnly(true),
        "VIEW_OFF" => ControlCommand::SetViewOnly(false),
        _ => return -2,
    };

    let Ok(bytes) = bincode::serialize(&cmd) else { return -3; };
    RT.block_on(async move {
        let mut guard = ACTIVE_CTRL_STREAM.lock().unwrap();
        if let Some(stream) = guard.as_mut() {
            let _ = stream.write_all(&(bytes.len() as u32).to_be_bytes()).await;
            let _ = stream.write_all(&bytes).await;
            return 0;
        }
        -4
    })
}

#[no_mangle]
pub extern "C" fn acessolp_free_string(s: *mut c_char) {
    if !s.is_null() {
        unsafe { drop(CString::from_raw(s)); }
    }
}
