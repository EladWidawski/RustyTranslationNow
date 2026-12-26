//! Gives the two sides of VB-CABLE clear names in Windows, or its own names back.
//! Windows keeps the name with the device, so it stays after a restart.

/// The side that the app plays into, and the side that Discord shows as a microphone.
pub const OURS: [&str; 2] = ["Rusty Cable", "Rusty Mic"];
pub const THEIRS: [&str; 2] = ["CABLE Input", "CABLE Output"];
/// The program runs itself with this argument when the change needs administrator rights.
pub const ARGUMENT: &str = "--rename-mic";

/// Changes the names, and asks Windows for administrator rights only if they are needed.
/// Errors are codes: no_cable, declined, rename. Success means that Windows shows the new names.
#[cfg(windows)]
pub fn change(ours: bool) -> anyhow::Result<()> {
    let names = if ours { OURS } else { THEIRS };
    if let Err(e) = device::set(names) {
        if e.to_string() == "no_cable" { return Err(e); }
        log::info!("rename without administrator rights: {e:#}");
        elevated(if ours { "on" } else { "off" })?;
    }
    // Windows needs a moment to show the names to other programs.
    for _ in 0..20 {
        if device::names()? == names { return Ok(()); }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    anyhow::bail!("rename: {:?}", device::names()?)
}

#[cfg(not(windows))]
pub fn change(_ours: bool) -> anyhow::Result<()> {
    anyhow::bail!("rename: Windows only")
}

/// The administrator's part, in a second process. Returns its exit code.
pub fn main(ours: bool) -> i32 {
    #[cfg(windows)]
    {
        match device::set(if ours { OURS } else { THEIRS }) {
            Ok(()) => 0,
            Err(e) if e.to_string() == "no_cable" => 2,
            Err(_) => 1,
        }
    }
    #[cfg(not(windows))]
    { let _ = ours; 1 }
}

#[cfg(windows)]
fn elevated(value: &str) -> anyhow::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (verb, file) = (wide("runas".as_ref()), wide(std::env::current_exe()?.as_os_str()));
    let arguments = wide(format!("{ARGUMENT} {value}").as_ref());
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = arguments.as_ptr();
        if ShellExecuteExW(&mut info) == 0 {
            let code = GetLastError();
            if code == ERROR_CANCELLED { anyhow::bail!("declined"); }
            anyhow::bail!("rename: Windows error {code}");
        }
        let mut code = 1;
        WaitForSingleObject(info.hProcess, 60_000);
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        match code { 0 => Ok(()), 2 => anyhow::bail!("no_cable"), c => anyhow::bail!("rename: code {c}") }
    }
}

#[cfg(windows)]
mod device {
    use anyhow::{anyhow, Result};
    use windows::core::{GUID, PWSTR};
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Variant::VT_LPWSTR;

    /// The part of the name that the user can change in Windows sound settings.
    const NAME: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 2 };
    const DRIVER: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x026e516e_b814_414b_83cd_856d6fef4822), pid: 2 };

    fn text(device: &IMMDevice, key: &PROPERTYKEY) -> Result<String> {
        Ok(unsafe { device.OpenPropertyStore(STGM_READ)?.GetValue(key)? }.to_string())
    }

    /// The cable's side for playing, or for recording. Its extra 16 channel side is left alone.
    fn find(flow: EDataFlow) -> Result<IMMDevice> {
        unsafe {
            // Already started on this thread, perhaps in another mode: both are fine here.
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let list = all.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
            for i in 0..list.GetCount()? {
                let device = list.Item(i)?;
                let ours = text(&device, &DRIVER).unwrap_or_default().contains(crate::audio::CABLE_DRIVER);
                if ours && !text(&device, &NAME)?.to_lowercase().contains("16ch") {
                    return Ok(device);
                }
            }
        }
        Err(anyhow!("no_cable"))
    }

    pub fn names() -> Result<[String; 2]> {
        Ok([text(&find(eRender)?, &NAME)?, text(&find(eCapture)?, &NAME)?])
    }

    /// A text the way that this property has to be stored.
    fn value(name: &str) -> Result<PROPVARIANT> {
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let mut out = PROPVARIANT::default();
        unsafe {
            let copy = CoTaskMemAlloc(wide.len() * 2) as *mut u16;
            if copy.is_null() { return Err(anyhow!("memory")); }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), copy, wide.len());
            let inner = &mut *out.Anonymous.Anonymous;
            inner.vt = VT_LPWSTR;
            inner.Anonymous.pwszVal = PWSTR(copy); // freed when `out` is dropped
        }
        Ok(out)
    }

    pub fn set(names: [&str; 2]) -> Result<()> {
        // Both are found before the first one is changed.
        for (device, name) in [find(eRender)?, find(eCapture)?].iter().zip(names) {
            if text(device, &NAME)? == name { continue; }
            unsafe {
                let store = device.OpenPropertyStore(STGM_READWRITE)?;
                store.SetValue(&NAME, &value(name)?)?;
                store.Commit()?;
            }
        }
        Ok(())
    }
}

/// Whether the cable has our names now, or None without a cable.
pub fn renamed() -> Option<bool> {
    #[cfg(windows)]
    { device::names().ok().map(|n| n == OURS) }
    #[cfg(not(windows))]
    { None }
}
