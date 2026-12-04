#[cfg(windows)]
pub mod win_capture {
    use crate::desktop::win_desktop::sync_input_desktop;
    use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
        EnumDisplayMonitors, GetDC, GetDIBits, ReleaseDC, SelectObject, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC, HMONITOR, SRCCOPY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };

    #[derive(Debug, Clone)]
    pub struct MonitorRect {
        pub index: usize,
        pub x: i32,
        pub y: i32,
        pub width: i32,
        pub height: i32,
    }

    /// Lista todos os monitores conectados ou o monitor virtual (quando headless)
    pub fn list_monitors() -> Vec<MonitorRect> {
        let mut monitors: Vec<MonitorRect> = Vec::new();
        unsafe extern "system" fn callback(
            _hmon: HMONITOR,
            _hdc: HDC,
            rect: *mut RECT,
            lparam: LPARAM,
        ) -> BOOL {
            let list = &mut *(lparam.0 as *mut Vec<MonitorRect>);
            let r = *rect;
            list.push(MonitorRect {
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

    /// Captura a tela inteira (todos os monitores) ou um monitor específico em pixels BGRA
    pub fn capture_screen(monitor_index: Option<usize>) -> anyhow::Result<(i32, i32, Vec<u8>)> {
        let _ = sync_input_desktop();

        let (x, y, width, height) = match monitor_index {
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

        if width <= 0 || height <= 0 {
            anyhow::bail!("Nenhuma tela ativa (instale o driver de monitor virtual AcessoLP)");
        }

        unsafe {
            let hdc_screen = GetDC(None);
            let hdc_mem = CreateCompatibleDC(hdc_screen);
            let hbm = CreateCompatibleBitmap(hdc_screen, width, height);
            let old_obj = SelectObject(hdc_mem, hbm);

            let _ = BitBlt(hdc_mem, 0, 0, width, height, hdc_screen, x, y, SRCCOPY);

            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height, // Top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let mut buffer = vec![0u8; (width * height * 4) as usize];
            GetDIBits(
                hdc_mem,
                hbm,
                0,
                height as u32,
                Some(buffer.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );

            SelectObject(hdc_mem, old_obj);
            let _ = DeleteObject(hbm);
            let _ = DeleteDC(hdc_mem);
            ReleaseDC(None, hdc_screen);

            Ok((width, height, buffer))
        }
    }
}
