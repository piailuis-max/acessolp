use crate::protocol::{ControlCommand, HostEvent, MonitorInfo, VideoFrameHeader};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::{interval, Duration};

pub fn encode_bgra_to_bmp(width: i32, height: i32, bgra: &[u8]) -> Vec<u8> {
    let pixel_bytes = bgra.len() as u32;
    let file_size = 54 + pixel_bytes;
    let mut bmp = Vec::with_capacity(file_size as usize);

    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&file_size.to_le_bytes());
    bmp.extend_from_slice(&0u16.to_le_bytes());
    bmp.extend_from_slice(&0u16.to_le_bytes());
    bmp.extend_from_slice(&54u32.to_le_bytes());

    bmp.extend_from_slice(&40u32.to_le_bytes());
    bmp.extend_from_slice(&width.to_le_bytes());
    bmp.extend_from_slice(&(-height).to_le_bytes());
    bmp.extend_from_slice(&1u16.to_le_bytes());
    bmp.extend_from_slice(&32u16.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&pixel_bytes.to_le_bytes());
    bmp.extend_from_slice(&2835i32.to_le_bytes());
    bmp.extend_from_slice(&2835i32.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());

    bmp.extend_from_slice(bgra);
    bmp
}

pub async fn run_host_session_loop(conn: quinn::Connection) -> anyhow::Result<()> {
    let selected_monitor: Arc<Mutex<Option<usize>>> = Arc::new(Mutex::new(None));
    let view_only = Arc::new(AtomicBool::new(false));

    let video_conn = conn.clone();
    let video_mon = selected_monitor.clone();
    let video_task = tokio::spawn(async move {
        let Ok(mut video_stream) = video_conn.open_uni().await else { return };
        let mut ticker = interval(Duration::from_millis(66));

        loop {
            ticker.tick().await;
            let mon_idx = *video_mon.lock().unwrap();

            #[cfg(windows)]
            let frame_res = win_backend::capture_screen_scaled(mon_idx);

            #[cfg(not(windows))]
            let frame_res: anyhow::Result<(i32, i32, Vec<u8>)> = {
                // Frame de keep-alive visual (640x360 azul escuro) enquanto MediaProjection nao e ativado no Android
                let (w, h) = (640, 360);
                let mut buf = vec![0u8; (w * h * 4) as usize];
                for px in buf.chunks_exact_mut(4) {
                    px[0] = 0x26; // B
                    px[1] = 0x1B; // G
                    px[2] = 0x16; // R
                    px[3] = 0xFF; // A
                }
                Ok((w, h, buf))
            };

            if let Ok((w, h, raw_bgra)) = frame_res {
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

    if let Ok((mut ctrl_send, mut ctrl_recv)) = conn.accept_bi().await {
        #[cfg(windows)]
        {
            let monitors: Vec<MonitorInfo> = win_backend::list_monitors();
            if let Ok(ev_bytes) = bincode::serialize(&HostEvent::MonitorList(monitors)) {
                let _ = ctrl_send.write_all(&(ev_bytes.len() as u32).to_be_bytes()).await;
                let _ = ctrl_send.write_all(&ev_bytes).await;
            }
        }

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
                    ControlCommand::MouseMove { norm_x, norm_y, left_click } if !is_view_only => {
                        win_backend::inject_mouse_move(norm_x, norm_y, left_click);
                    }
                    #[cfg(windows)]
                    ControlCommand::KeyEvent { vk, key_up } if !is_view_only => {
                        win_backend::inject_key(vk, key_up);
                    }
                    #[cfg(windows)]
                    ControlCommand::SendCtrlAltDel if !is_view_only => {
                        let _ = win_backend::send_ctrl_alt_del();
                    }
                    _ => {}
                }
            }
        }
    } else {
        let _ = conn.closed().await;
    }

    video_task.abort();
    Ok(())
}

#[cfg(windows)]
pub mod win_backend {
    use crate::protocol::MonitorInfo;
    use windows::core::PCSTR;
    use windows::Win32::Foundation::{BOOL, FreeLibrary, HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
        EnumDisplayMonitors, GetDC, GetDIBits, ReleaseDC, SelectObject, SetStretchBltMode,
        StretchBlt, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HALFTONE, HDC,
        HMONITOR, SRCCOPY,
    };
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
    use windows::Win32::System::StationsAndDesktops::{
        CloseDesktop, OpenInputDesktop, SetThreadDesktop, DESKTOP_ACCESS_FLAGS, HDESK,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
        MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE,
        MOUSEINPUT, VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_SHIFT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        DrawIconEx, GetCursorInfo, GetIconInfo, GetSystemMetrics, CURSORINFO, CURSOR_SHOWING,
        DI_NORMAL, ICONINFO, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };

    pub fn sync_input_desktop() -> anyhow::Result<()> {
        unsafe {
            let flags = DESKTOP_ACCESS_FLAGS(0x01FF);
            let hdesk: HDESK = OpenInputDesktop(Default::default(), false, flags)?;
            if let Err(e) = SetThreadDesktop(hdesk) {
                let _ = CloseDesktop(hdesk);
                return Err(e.into());
            }
            let _ = CloseDesktop(hdesk);
        }
        Ok(())
    }

    pub fn list_monitors() -> Vec<MonitorInfo> {
        let mut monitors: Vec<MonitorInfo> = Vec::new();
        unsafe extern "system" fn callback(
            _hmon: HMONITOR,
            _hdc: HDC,
            rect: *mut RECT,
            lparam: LPARAM,
        ) -> BOOL {
            let list = &mut *(lparam.0 as *mut Vec<MonitorInfo>);
            let r = *rect;
            list.push(MonitorInfo {
                index: list.len(),
                x: r.left,
                y: r.top,
                width: r.right - r.left,
                height: r.bottom - r.top,
            });
            BOOL(1)
        }
        unsafe {
            let _ = EnumDisplayMonitors(
                HDC::default(),
                None,
                Some(callback),
                LPARAM(&mut monitors as *mut _ as isize),
            );
        }
        monitors
    }

    /// Desenha o cursor atual do Windows dentro do HDC capturado
    unsafe fn draw_real_cursor(hdc_mem: HDC, origin_x: i32, origin_y: i32, scale: f32) {
        let mut ci = CURSORINFO {
            cbSize: std::mem::size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        if GetCursorInfo(&mut ci).is_ok() && (ci.flags.0 & CURSOR_SHOWING.0) != 0 {
            let mut hotspot_x = 0;
            let mut hotspot_y = 0;
            let mut ii = ICONINFO::default();
            if GetIconInfo(ci.hCursor, &mut ii).is_ok() {
                hotspot_x = ii.xHotspot as i32;
                hotspot_y = ii.yHotspot as i32;
                if !ii.hbmMask.is_invalid() {
                    let _ = DeleteObject(ii.hbmMask);
                }
                if !ii.hbmColor.is_invalid() {
                    let _ = DeleteObject(ii.hbmColor);
                }
            }
            let draw_x = (((ci.ptScreenPos.x - origin_x - hotspot_x) as f32) * scale).round() as i32;
            let draw_y = (((ci.ptScreenPos.y - origin_y - hotspot_y) as f32) * scale).round() as i32;
            let _ = DrawIconEx(hdc_mem, draw_x, draw_y, ci.hCursor, 0, 0, 0, None, DI_NORMAL);
        }
    }

    pub fn capture_screen_scaled(monitor_index: Option<usize>) -> anyhow::Result<(i32, i32, Vec<u8>)> {
        let _ = sync_input_desktop();

        let (x, y, src_w, src_h) = match monitor_index {
            Some(idx) => {
                let mons = list_monitors();
                let m = mons.get(idx).ok_or_else(|| anyhow::anyhow!("Monitor inválido"))?;
                (m.x, m.y, m.width, m.height)
            }
            None => unsafe {
                (
                    GetSystemMetrics(SM_XVIRTUALSCREEN),
                    GetSystemMetrics(SM_YVIRTUALSCREEN),
                    GetSystemMetrics(SM_CXVIRTUALSCREEN),
                    GetSystemMetrics(SM_CYVIRTUALSCREEN),
                )
            },
        };

        if src_w <= 0 || src_h <= 0 {
            anyhow::bail!("Nenhuma tela ativa");
        }

        let scale = if src_w > 1280 { 1280.0 / (src_w as f32) } else { 1.0 };
        let (dst_w, dst_h) = if src_w > 1280 {
            (1280, ((src_h as f32) * scale).round() as i32)
        } else {
            (src_w, src_h)
        };

        unsafe {
            let hdc_screen = GetDC(HWND::default());
            let hdc_mem = CreateCompatibleDC(hdc_screen);
            let hbm = CreateCompatibleBitmap(hdc_screen, dst_w, dst_h);
            let old_obj = SelectObject(hdc_mem, hbm);

            if dst_w != src_w {
                let _ = SetStretchBltMode(hdc_mem, HALFTONE);
                let _ = StretchBlt(
                    hdc_mem, 0, 0, dst_w, dst_h,
                    hdc_screen, x, y, src_w, src_h,
                    SRCCOPY,
                );
            } else {
                let _ = BitBlt(hdc_mem, 0, 0, dst_w, dst_h, hdc_screen, x, y, SRCCOPY);
            }

            // Desenha o ponteiro do mouse visível no frame transmitido
            draw_real_cursor(hdc_mem, x, y, scale);

            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: dst_w,
                    biHeight: -dst_h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let mut buffer = vec![0u8; (dst_w * dst_h * 4) as usize];
            GetDIBits(
                hdc_mem,
                hbm,
                0,
                dst_h as u32,
                Some(buffer.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );

            SelectObject(hdc_mem, old_obj);
            let _ = DeleteObject(hbm);
            let _ = DeleteDC(hdc_mem);
            ReleaseDC(HWND::default(), hdc_screen);

            Ok((dst_w, dst_h, buffer))
        }
    }

    pub fn send_ctrl_alt_del() -> anyhow::Result<()> {
        let _ = sync_input_desktop();
        unsafe {
            // 1. Tenta SendSAS oficial (funciona quando o agente roda como serviço SYSTEM ou política SAS ativa)
            if let Ok(lib) = LoadLibraryA(PCSTR(b"sas.dll\0".as_ptr())) {
                if let Some(proc) = GetProcAddress(lib, PCSTR(b"SendSAS\0".as_ptr())) {
                    let send_sas: extern "system" fn(BOOL) = std::mem::transmute(proc);
                    send_sas(BOOL(0));
                }
                let _ = FreeLibrary(lib);
            }

            // 2. Fallback em modo usuário: Ctrl+Shift+Esc (abre Gerenciador de Tarefas imediatamente)
            let inputs = [
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT { wVk: VK_CONTROL, ..Default::default() },
                    },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT { wVk: VK_SHIFT, ..Default::default() },
                    },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT { wVk: VK_ESCAPE, ..Default::default() },
                    },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT { wVk: VK_ESCAPE, dwFlags: KEYEVENTF_KEYUP, ..Default::default() },
                    },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT { wVk: VK_SHIFT, dwFlags: KEYEVENTF_KEYUP, ..Default::default() },
                    },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT { wVk: VK_CONTROL, dwFlags: KEYEVENTF_KEYUP, ..Default::default() },
                    },
                },
            ];
            SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
        Ok(())
    }

    pub fn inject_mouse_move(norm_x: i32, norm_y: i32, left_click: Option<bool>) {
        let _ = sync_input_desktop();
        let mut flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE;
        if let Some(down) = left_click {
            flags |= if down { MOUSEEVENTF_LEFTDOWN } else { MOUSEEVENTF_LEFTUP };
        }
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: norm_x,
                    dy: norm_y,
                    mouseData: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        unsafe {
            SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
        }
    }

    pub fn inject_key(vk: u16, key_up: bool) {
        let _ = sync_input_desktop();
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: 0,
                    dwFlags: if key_up { KEYEVENTF_KEYUP } else { Default::default() },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        unsafe {
            SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
        }
    }
}