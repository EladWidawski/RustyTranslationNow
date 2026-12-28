//! Copies text directly through Windows, because the window's own clipboard can refuse.

#[cfg(windows)]
pub fn copy(text: &str) -> anyhow::Result<()> {
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const UNICODE_TEXT: u32 = 13;
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        // Another program may hold the clipboard for a moment.
        if !(0..20).any(|_| OpenClipboard(std::ptr::null_mut()) != 0 || { std::thread::sleep(std::time::Duration::from_millis(20)); false }) {
            anyhow::bail!("the clipboard is in use");
        }
        EmptyClipboard();
        let memory = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
        let to = if memory.is_null() { std::ptr::null_mut() } else { GlobalLock(memory) as *mut u16 };
        let mut done = false;
        if !to.is_null() {
            std::ptr::copy_nonoverlapping(wide.as_ptr(), to, wide.len());
            GlobalUnlock(memory);
            done = !SetClipboardData(UNICODE_TEXT, memory).is_null(); // from here it belongs to Windows
        }
        if !done && !memory.is_null() { GlobalFree(memory); }
        CloseClipboard();
        if done { Ok(()) } else { anyhow::bail!("the clipboard refused the text") }
    }
}

#[cfg(not(windows))]
pub fn copy(text: &str) -> anyhow::Result<()> {
    // On Linux the text lives only as long as the program that offers it, so this is kept.
    static BOARD: std::sync::Mutex<Option<arboard::Clipboard>> = std::sync::Mutex::new(None);
    let mut board = BOARD.lock().unwrap_or_else(|e| e.into_inner());
    if board.is_none() { *board = Some(arboard::Clipboard::new()?); }
    Ok(board.as_mut().unwrap().set_text(text)?)
}
