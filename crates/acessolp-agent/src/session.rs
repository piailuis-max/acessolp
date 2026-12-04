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
        let mut ticker = interval(Duration::from_millis(33)); // ~30 FPS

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

    // 2. Stream de Controle (Cliente <-> Host)
    let (mut ctrl_send, mut ctrl_recv) = conn.accept_bi().await?;

    #[cfg(windows)]
    {
        let monitors: Vec<MonitorInfo> = crate::capture::win_capture::list_monitors()
            .into_iter()
            .map(|m| MonitorInfo { index: m.index, x: m.x, y: m.y, width: m.width, height: m.height })
            .collect();
        let init_msg = bincode::serialize(&HostEvent::MonitorList(monitors))?;
        ctrl_send.write_all(&(init_msg.len() as u32).to_be_bytes()).await?;
        ctrl_send.write_all(&init_msg).await?;
    }

    loop {
        let mut len_buf = [0u8; 4];
        if ctrl_recv.read_exact(&mut len_buf).await.is_err() { break; }
        let msg_len = u32::from_be_bytes(len_buf) as usize;
        if msg_len > 65536 { break; }

        let mut payload = vec![0u8; msg_len];
        if ctrl_recv.read_exact(&mut payload).await.is_err() { break; }

        if let Ok(cmd) = bincode::deserialize::<ControlCommand>(&payload) {
            let is_view_only = view_only.load(Ordering::Relaxed);
            match cmd {
                ControlCommand::SetViewOnly(flag) => view_only.store(flag, Ordering::Relaxed),
                ControlCommand::SelectMonitor { index } => *selected_monitor.lock().unwrap() = index,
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
    Ok(())
}
