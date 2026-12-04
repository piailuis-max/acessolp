#[cfg(windows)]
pub mod win_desktop {
    use std::ffi::c_void;
    use windows::core::PCSTR;
    use windows::Win32::Foundation::{BOOL, CloseHandle};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
    use windows::Win32::System::StationsAndDesktops::{
        CloseDesktop, OpenInputDesktop, SetThreadDesktop, DESKTOP_ACCESS_FLAGS, HDESK,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
        MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE,
        MOUSEINPUT, VIRTUAL_KEY,
    };
    use windows::Win32::UI::WindowsAndMessaging::DESKTOP_SWITCHDESKTOP;

    /// Sincroniza a thread atual com o desktop ativo (Default, Winlogon ou UAC)
    pub fn sync_input_desktop() -> anyhow::Result<()> {
        unsafe {
            let flags = DESKTOP_ACCESS_FLAGS(DESKTOP_SWITCHDESKTOP.0 | 0x01FF);
            let hdesk: HDESK = OpenInputDesktop(Default::default(), false, flags)?;
            if let Err(e) = SetThreadDesktop(hdesk) {
                let _ = CloseDesktop(hdesk);
                return Err(e.into());
            }
            let _ = CloseDesktop(hdesk);
        }
        Ok(())
    }

    /// Envia Ctrl+Alt+Del nativo do Windows (requer execução como Serviço LocalSystem)
    pub fn send_ctrl_alt_del() -> anyhow::Result<()> {
        unsafe {
            let lib = LoadLibraryA(PCSTR(b"sas.dll\0".as_ptr()))?;
            let proc = GetProcAddress(lib, PCSTR(b"SendSAS\0".as_ptr()));
            if let Some(func) = proc {
                let send_sas: extern "system" fn(BOOL) = std::mem::transmute(func);
                send_sas(BOOL(0)); // FALSE = chamado a partir de serviço
            }
            let _ = CloseHandle(lib);
        }
        Ok(())
    }

    /// Move o mouse em coordenadas normalizadas (0..65535) cobrindo todos os monitores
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

    /// Injeta tecla no desktop ativo (funciona inclusive na tela de senha)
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
