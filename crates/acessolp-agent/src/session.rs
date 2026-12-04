use crate::features::FileReceiver;
use acessolp_core::protocol::{ControlCommand, HostEvent, MonitorInfo, VideoFrameHeader};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::{interval, Duration};

pub async fn handle_remote_session(conn: quinn::Connection) -> anyhow::Result<()> {
    let selected_monitor: Arc<Mutex<Option<usize>>> = Arc::new(Mutex::new(None));
    let view_only = Arc::new(AtomicBool::new(false));

    // 1. Stream de Vídeo (Host -> Cliente)
    let video_conn = conn.clone();
    let video_mon = selected_monitor.clone();
    let video_task = tokio::spawn(async move {
        let Ok(mut video_stream) = video_conn.open_uni().await else { return };
        let mut ticker = interval(Duration::from_millis(33));

        loop {
            ticker.tick().await;
            let mon_idx = *video_mon.lock().unwrap();

            #[cfg(windows)]
            if let Ok((w, h, raw_bgra)) = crate::capture::win_capture::capture_screen(mon_idx) {
                let compressed = lz4_flex::compress_prepend_size(&raw_bgra);
                let header = VideoFrameHeader {
                    width: w,
                    height: h,
                    payload_len: compressed.len() as u32,
                };
                if let Ok(hdr_bytes) = bincode::serialize(&header) {
                    let hdr_len = (hdr_bytes.len() as u16).to_be_bytes();
                    if video_stream.write_all(&hdr_len).await.is_err() { break; }
                    if video_stream.write_all(&hdr_bytes).await.is_err() { break; }
                    if video_stream.write_all(&compressed).await.is_err() { break; }
                }
            }
        }
    });

    // 2. Stream de Controle, Arquivos e Clipboard
    let (ctrl_send, mut ctrl_recv) = conn.accept_bi().await?;
    let ctrl_send = Arc::new(tokio::sync::Mutex::new(ctrl_send));

    #[cfg(windows)]
    {
        let monitors: Vec<MonitorInfo> = crate::capture::win_capture::list_monitors()
            .into_iter()
            .map(|m| MonitorInfo { index: m.index, x: m.x, y: m.y, width: m.width, height: m.height })
            .collect();
        send_host_event(&ctrl_send, &HostEvent::MonitorList(monitors)).await?;
    }

    // Monitora área de transferência do Host para enviar ao Cliente (bidirecional)
    let clip_sender = ctrl_send.clone();
    let clip_task = tokio::spawn(async move {
        let mut ticker = interval(Duration::from_millis(600));
        let mut last_clip = String::new();
        loop {
            ticker.tick().await;
            #[cfg(windows)]
            if let Some(current) = crate::features::win_clipboard::get_text() {
                if !current.is_empty() && current != last_clip {
                    last_clip = current.clone();
                    if send_host_event(&clip_sender, &HostEvent::ClipboardText(current)).await.is_err() {
                        break;
                    }
                }
            }
        }
    });

    let mut file_receiver = FileReceiver::new();

    loop {
        let mut len_buf = [0u8; 4];
        if ctrl_recv.read_exact(&mut len_buf).await.is_err() { break; }
        let msg_len = u32::from_be_bytes(len_buf) as usize;
        if msg_len > 2_097_152 { break; }

        let mut payload = vec![0u8; msg_len];
        if ctrl_recv.read_exact(&mut payload).await.is_err() { break; }

        if let Ok(cmd) = bincode::deserialize::<ControlCommand>(&payload) {
            let is_view_only = view_only.load(Ordering::Relaxed);
            match cmd {
                ControlCommand::SetViewOnly(flag) => view_only.store(flag, Ordering::Relaxed),
                ControlCommand::SelectMonitor { index } => *selected_monitor.lock().unwrap() = index,
                #[cfg(windows)]
                ControlCommand::ClipboardText(text) => {
                    let _ = crate::features::win_clipboard::set_text(&text);
                }
                ControlCommand::FileStart { transfer_id, file_name, is_upload: true, .. } => {
                    let _ = file_receiver.start_upload(transfer_id, &file_name);
                }
                ControlCommand::FileChunk { transfer_id, data, .. } => {
                    let _ = file_receiver.write_chunk(transfer_id, &data);
                }
                ControlCommand::FileCancel { transfer_id } => {
                    file_receiver.cancel(transfer_id);
                }
                ControlCommand::FileFinish { transfer_id, expected_sha256 } => {
                    let event = match file_receiver.finish_and_verify(transfer_id, &expected_sha256) {
                        Ok(saved_path) => HostEvent::FileAck {
                            transfer_id,
                            verified: true,
                            message: format!("Salvo e verificado (SHA-256 OK): {}", saved_path),
                        },
                        Err(e) => HostEvent::FileAck {
                            transfer_id,
                            verified: false,
                            message: e.to_string(),
                        },
                    };
                    let _ = send_host_event(&ctrl_send, &event).await;
                }
                #[cfg(windows)]
                ControlCommand::TriggerSelfUpdate { download_url, .. } => {
                    let _ = crate::features::win_clipboard::apply_staged_update(&download_url);
                }
                #[cfg(windows)]
                ControlCommand::MouseMove { norm_x, norm_y, left_click } if !is_view_only => {
                    crate::desktop::win_desktop::inject_mouse_move(norm_x, norm_y, left_click);
                }
                #[cfg(windows)]
                ControlCommand::KeyEvent { vk, key_up } if !is_view_only => {
                    crate::desktop::win_desktop::inject_key(vk, key_up);
                }
                #[cfg(windows)]
                ControlCommand::SendCtrlAltDel if !is_view_only => {
                    let _ = crate::desktop::win_desktop::send_ctrl_alt_del();
                }
                _ => {}
            }
        }
    }

    video_task.abort();
    clip_task.abort();
    Ok(())
}

async fn send_host_event(
    send: &Arc<tokio::sync::Mutex<quinn::SendStream>>,
    event: &HostEvent,
) -> anyhow::Result<()> {
    let bytes = bincode::serialize(event)?;
    let mut guard = send.lock().await;
    guard.write_all(&(bytes.len() as u32).to_be_bytes()).await?;
    guard.write_all(&bytes).await?;
    Ok(())
}
