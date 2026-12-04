use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;

pub struct FileReceiver {
    active: HashMap<u64, (PathBuf, PathBuf, File)>,
}

impl FileReceiver {
    pub fn new() -> Self {
        Self { active: HashMap::new() }
    }

    pub fn start_upload(&mut self, transfer_id: u64, file_name: &str) -> anyhow::Result<()> {
        let base_dir = std::env::temp_dir().join("AcessoLP_Recebidos");
        fs::create_dir_all(&base_dir)?;
        let safe_name = std::path::Path::new(file_name)
            .file_name()
            .unwrap_or_default();
        let final_path = base_dir.join(safe_name);
        let temp_path = base_dir.join(format!("{}.part", transfer_id));
        let file = File::create(&temp_path)?;
        self.active.insert(transfer_id, (temp_path, final_path, file));
        Ok(())
    }

    pub fn write_chunk(&mut self, transfer_id: u64, data: &[u8]) -> anyhow::Result<()> {
        if let Some((_, _, file)) = self.active.get_mut(&transfer_id) {
            file.write_all(data)?;
        }
        Ok(())
    }

    pub fn cancel(&mut self, transfer_id: u64) {
        if let Some((temp_path, _, _)) = self.active.remove(&transfer_id) {
            let _ = fs::remove_file(temp_path);
        }
    }

    /// Confere SHA-256 antes de liberar o arquivo final
    pub fn finish_and_verify(&mut self, transfer_id: u64, expected_sha256: &[u8; 32]) -> anyhow::Result<String> {
        let (temp_path, final_path, mut file) = self
            .active
            .remove(&transfer_id)
            .ok_or_else(|| anyhow::anyhow!("Transferência não encontrada"))?;
        file.flush()?;
        drop(file);

        let mut check_file = File::open(&temp_path)?;
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = check_file.read(&mut buf)?;
            if n == 0 { break; }
            hasher.update(&buf[..n]);
        }
        drop(check_file);

        let actual: [u8; 32] = hasher.finalize().into();
        if &actual != expected_sha256 {
            let _ = fs::remove_file(&temp_path);
            anyhow::bail!("Arquivo corrompido: SHA-256 divergente!");
        }

        fs::rename(&temp_path, &final_path)?;
        Ok(final_path.to_string_lossy().to_string())
    }
}

#[cfg(windows)]
pub mod win_clipboard {
    use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
    };

    const CF_UNICODETEXT: u32 = 13;

    pub fn set_text(text: &str) -> anyhow::Result<()> {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes_len = wide.len() * 2;
        unsafe {
            OpenClipboard(HWND::default())?;
            let _ = EmptyClipboard();
            let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes_len)?;
            let ptr = GlobalLock(hmem) as *mut u16;
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                let _ = GlobalUnlock(hmem);
                let _ = SetClipboardData(CF_UNICODETEXT, HANDLE(hmem.0));
            }
            let _ = CloseClipboard();
        }
        Ok(())
    }

    pub fn get_text() -> Option<String> {
        unsafe {
            OpenClipboard(HWND::default()).ok()?;
            let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
            let hmem = HGLOBAL(handle.0);
            let ptr = GlobalLock(hmem) as *const u16;
            let result = if !ptr.is_null() {
                let mut len = 0;
                while *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let s = String::from_utf16_lossy(slice);
                let _ = GlobalUnlock(hmem);
                Some(s)
            } else {
                None
            };
            let _ = CloseClipboard();
            result
        }
    }

    /// Agenda a troca do executável do Serviço Windows e reinicia o AcessoLPService
    pub fn apply_staged_update(new_exe_path: &str) -> anyhow::Result<()> {
        let current_exe = std::env::current_exe()?;
        let bat_path = std::env::temp_dir().join("acessolp_update.bat");
        let script = format!(
            "@echo off\r\ntimeout /t 2 /nobreak > nul\r\nnet stop AcessoLPService\r\ncopy /Y \"{}\" \"{}\"\r\nnet start AcessoLPService\r\ndel \"%~f0\"\r\n",
            new_exe_path,
            current_exe.display()
        );
        std::fs::write(&bat_path, script)?;
        std::process::Command::new("cmd")
            .args(["/C", "start", "/B", &bat_path.to_string_lossy()])
            .spawn()?;
        Ok(())
    }
}
