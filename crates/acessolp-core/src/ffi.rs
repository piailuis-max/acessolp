use crate::identity::DeviceIdentity;
use crate::lan::LanDiscovery;
use crate::protocol::{ControlCommand, VideoFrameHeader};
use crate::screen_stream::{encode_bgra_to_bmp, run_host_session_loop};
use crate::transport::{connect_to_peer, run_host_listener, LAST_NET_ERROR};
use once_cell::sync::Lazy;
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::net::SocketAddr;
use std::os::raw::c_char;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::runtime::Runtime;

static RT: Lazy<Runtime> = Lazy::new(|| Runtime::new().expect("Falha ao criar runtime Tokio"));
static ACTIVE_CTRL_STREAM: Lazy<Mutex<Option<quinn::SendStream>>> = Lazy::new(|| Mutex::new(None));
static ACTIVE_CLIENT_SESSION: Lazy<Mutex<Option<(quinn::Endpoint, quinn::Connection)>>> = Lazy::new(|| Mutex::new(None));
static LATEST_FRAME_BMP: Lazy<Mutex<Option<Vec<u8>>>> = Lazy::new(|| Mutex::new(None));
static HOST_RUNNING: AtomicBool = AtomicBool::new(false);
static CONFIG_DIR: Lazy<Mutex<Option<PathBuf>>> = Lazy::new(|| Mutex::new(None));
static CURRENT_TEMP_PASS: Lazy<Mutex<String>> = Lazy::new(|| Mutex::new(String::new()));
static FIXED_EASY_PASS: Lazy<Mutex<Option<String>>> = Lazy::new(|| Mutex::new(None));
static KNOWN_PEERS: Lazy<Mutex<HashMap<String, SocketAddr>>> = Lazy::new(|| Mutex::new(HashMap::new()));

#[derive(Serialize, Deserialize, Default)]
struct PersistentDeviceConfig {
    device_id: String,
    easy_access_enabled: bool,
    easy_access_password: String,
}

fn config_file_path() -> PathBuf {
    if let Some(dir) = CONFIG_DIR.lock().unwrap().as_ref() {
        let _ = std::fs::create_dir_all(dir);
        return dir.join("acessolp_device.json");
    }
    let fallback = std::env::temp_dir().join("AcessoLP");
    let _ = std::fs::create_dir_all(&fallback);
    fallback.join("acessolp_device.json")
}

fn load_or_create_config() -> PersistentDeviceConfig {
    let path = config_file_path();
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(cfg) = serde_json::from_str::<PersistentDeviceConfig>(&raw) {
            if !cfg.device_id.is_empty() {
                return cfg;
            }
        }
    }
    let id = DeviceIdentity::generate().device_id;
    let cfg = PersistentDeviceConfig {
        device_id: id,
        easy_access_enabled: false,
        easy_access_password: String::new(),
    };
    save_config(&cfg);
    cfg
}

fn save_config(cfg: &PersistentDeviceConfig) {
    let path = config_file_path();
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(path, json);
    }
}

fn generate_random_pass() -> String {
    const CHARSET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::thread_rng();
    (0..6)
        .map(|_| CHARSET[rng.gen_range(0..CHARSET.len())] as char)
        .collect()
}

fn get_all_valid_passwords() -> Vec<String> {
    let mut list = vec![CURRENT_TEMP_PASS.lock().unwrap().clone()];
    if let Some(fixed) = FIXED_EASY_PASS.lock().unwrap().clone() {
        if !fixed.is_empty() {
            list.push(fixed);
        }
    }
    list
}

#[no_mangle]
pub extern "C" fn acessolp_start_host_json(
    hostname_ptr: *const c_char,
    storage_dir_ptr: *const c_char,
) -> *mut c_char {
    if !storage_dir_ptr.is_null() {
        let dir_str = unsafe { CStr::from_ptr(storage_dir_ptr).to_string_lossy().into_owned() };
        if !dir_str.is_empty() {
            *CONFIG_DIR.lock().unwrap() = Some(PathBuf::from(dir_str));
        }
    }

    let hostname = if hostname_ptr.is_null() {
        "DISPOSITIVO-LP".to_string()
    } else {
        unsafe { CStr::from_ptr(hostname_ptr).to_string_lossy().into_owned() }
    };

    let cfg = load_or_create_config();
    let device_id = cfg.device_id.clone();

    let mut temp_guard = CURRENT_TEMP_PASS.lock().unwrap();
    if temp_guard.is_empty() {
        *temp_guard = generate_random_pass();
    }
    let temp_pass = temp_guard.clone();
    drop(temp_guard);

    *FIXED_EASY_PASS.lock().unwrap() = if cfg.easy_access_enabled && !cfg.easy_access_password.is_empty() {
        Some(cfg.easy_access_password.clone())
    } else {
        None
    };

    let port: u16 = 45890;

    if !HOST_RUNNING.swap(true, Ordering::SeqCst) {
        let adv_id = device_id.clone();
        let adv_host = hostname.clone();
        RT.spawn(async move {
            let _lan_keepalive = match LanDiscovery::new() {
                Ok(lan) => {
                    let _ = lan.advertise(&adv_id, &adv_host, port, "0.1.0");
                    Some(lan)
                }
                Err(_) => None,
            };
            let _ = run_host_listener(
                format!("0.0.0.0:{}", port).parse().unwrap(),
                Arc::new(get_all_valid_passwords),
                |conn| async move { run_host_session_loop(conn).await },
            )
            .await;
            HOST_RUNNING.store(false, Ordering::SeqCst);
        });
    }

    let json = serde_json::json!({
        "id": device_id,
        "temp_password": temp_pass,
        "easy_enabled": cfg.easy_access_enabled,
        "easy_password": cfg.easy_access_password,
        "port": port,
    })
    .to_string();

    CString::new(json).unwrap().into_raw()
}

#[no_mangle]
pub extern "C" fn acessolp_update_passwords(
    fixed_pass_ptr: *const c_char,
    easy_enabled: i32,
    renew_temp: i32,
) -> *mut c_char {
    if renew_temp != 0 {
        *CURRENT_TEMP_PASS.lock().unwrap() = generate_random_pass();
    }

    let mut cfg = load_or_create_config();
    cfg.easy_access_enabled = easy_enabled != 0;

    if !fixed_pass_ptr.is_null() {
        let fixed = unsafe { CStr::from_ptr(fixed_pass_ptr).to_string_lossy().into_owned() };
        cfg.easy_access_password = fixed.trim().to_string();
    }

    *FIXED_EASY_PASS.lock().unwrap() = if cfg.easy_access_enabled && !cfg.easy_access_password.is_empty() {
        Some(cfg.easy_access_password.clone())
    } else {
        None
    };

    save_config(&cfg);

    let temp = CURRENT_TEMP_PASS.lock().unwrap().clone();
    CString::new(temp).unwrap().into_raw()
}

#[no_mangle]
pub extern "C" fn acessolp_scan_lan_json() -> *mut c_char {
    let json = RT.block_on(async {
        let Ok(lan) = LanDiscovery::new() else { return "[]".to_string() };
        let Ok(mut rx) = lan.browse() else { return "[]".to_string() };
        let mut list = Vec::new();
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(1800);
        while let Ok(Some(peer)) = tokio::time::timeout_at(deadline, rx.recv()).await {
            let sock = SocketAddr::new(peer.ip, peer.port);
            KNOWN_PEERS.lock().unwrap().insert(peer.device_id.clone(), sock);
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

#[no_mangle]
pub extern "C" fn acessolp_connect(target_ptr: *const c_char, pass_ptr: *const c_char) -> i32 {
    if target_ptr.is_null() || pass_ptr.is_null() { return -1; }
    let target_raw = unsafe { CStr::from_ptr(target_ptr).to_string_lossy().trim().to_string() };
    let pass_str = unsafe { CStr::from_ptr(pass_ptr).to_string_lossy().trim().to_string() };

    let resolved_addr: Option<SocketAddr> = if let Ok(sock) = target_raw.parse::<SocketAddr>() {
        Some(sock)
    } else if let Ok(ip) = target_raw.parse::<std::net::IpAddr>() {
        Some(SocketAddr::new(ip, 45890))
    } else {
        let host_only = target_raw.split(':').next().unwrap_or(&target_raw);
        KNOWN_PEERS.lock().unwrap().get(host_only).copied()
    };

    let Some(addr) = resolved_addr else {
        crate::transport::set_last_error(format!(
            "ID/IP '{}' nao encontrado na rede local (clique em atualizar)",
            target_raw
        ));
        return -2;
    };

    *LATEST_FRAME_BMP.lock().unwrap() = None;

    let res = RT.block_on(async move {
        let (endpoint, conn) = connect_to_peer(addr, &pass_str).await?;
        *ACTIVE_CLIENT_SESSION.lock().unwrap() = Some((endpoint, conn.clone()));
        let (send, _recv) = conn.open_bi().await?;
        *ACTIVE_CTRL_STREAM.lock().unwrap() = Some(send);

        // Tarefa em segundo plano para receber o stream de vídeo do host e montar BMP
        let rx_conn = conn.clone();
        tokio::spawn(async move {
            if let Ok(mut uni) = rx_conn.accept_uni().await {
                loop {
                    let mut hdr_len_buf = [0u8; 2];
                    if uni.read_exact(&mut hdr_len_buf).await.is_err() { break; }
                    let hdr_len = u16::from_be_bytes(hdr_len_buf) as usize;
                    let mut hdr_buf = vec![0u8; hdr_len];
                    if uni.read_exact(&mut hdr_buf).await.is_err() { break; }

                    let Ok(header) = bincode::deserialize::<VideoFrameHeader>(&hdr_buf) else { break };
                    if header.payload_len > 16_777_216 { break; }

                    let mut compressed = vec![0u8; header.payload_len as usize];
                    if uni.read_exact(&mut compressed).await.is_err() { break; }

                    if let Ok(raw_bgra) = lz4_flex::decompress_size_prepended(&compressed) {
                        let bmp = encode_bgra_to_bmp(header.width, header.height, &raw_bgra);
                        *LATEST_FRAME_BMP.lock().unwrap() = Some(bmp);
                    }
                }
            }
        });

        Ok::<(), anyhow::Error>(())
    });

    match res {
        Ok(()) => 0,
        Err(e) => {
            if LAST_NET_ERROR.lock().unwrap().is_empty() {
                crate::transport::set_last_error(format!("Erro sessao: {}", e));
            }
            -3
        }
    }
}

/// Copia o último frame BMP recebido para o buffer do Flutter; retorna bytes copiados (0 se não houver frame novo)
#[no_mangle]
pub extern "C" fn acessolp_poll_frame(out_buf: *mut u8, max_len: i32) -> i32 {
    if out_buf.is_null() || max_len <= 0 {
        return 0;
    }
    let mut guard = LATEST_FRAME_BMP.lock().unwrap();
    if let Some(frame) = guard.take() {
        if frame.len() <= max_len as usize {
            unsafe {
                std::ptr::copy_nonoverlapping(frame.as_ptr(), out_buf, frame.len());
            }
            return frame.len() as i32;
        }
    }
    0
}

#[no_mangle]
pub extern "C" fn acessolp_send_cmd_json(cmd_json_ptr: *const c_char) -> i32 {
    if cmd_json_ptr.is_null() { return -1; }
    let raw = unsafe { CStr::from_ptr(cmd_json_ptr).to_string_lossy() };

    let cmd = if let Some(rest) = raw.strip_prefix("MOUSE:") {
        let parts: Vec<&str> = rest.split(':').collect();
        if parts.len() >= 3 {
            let x = parts[0].parse::<i32>().unwrap_or(0);
            let y = parts[1].parse::<i32>().unwrap_or(0);
            let click = match parts[2] {
                "1" => Some(true),
                "0" => Some(false),
                _ => None,
            };
            ControlCommand::MouseMove { norm_x: x, norm_y: y, left_click: click }
        } else {
            return -2;
        }
    } else if let Some(mon_str) = raw.strip_prefix("MON:") {
        let idx = if mon_str == "ALL" { None } else { mon_str.parse::<usize>().ok() };
        ControlCommand::SelectMonitor { index: idx }
    } else {
        match raw.as_ref() {
            "CAD" => ControlCommand::SendCtrlAltDel,
            "VIEW_ON" => ControlCommand::SetViewOnly(true),
            "VIEW_OFF" => ControlCommand::SetViewOnly(false),
            _ => return -2,
        }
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

#[no_mangle]
pub extern "C" fn acessolp_last_error() -> *mut c_char {
    let err = LAST_NET_ERROR.lock().unwrap().clone();
    CString::new(err).unwrap().into_raw()
}