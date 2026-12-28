//! Global hotkeys. A combination is "ctrl+alt+84": modifiers and a Windows virtual key code, so
//! the keyboard layout does not matter. Only the chosen keys are looked at; there is no keyboard
//! hook, nothing else is read, and games still receive the key.
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub type Bindings = Arc<Mutex<BTreeMap<String, String>>>;
const MODS: [(&str, i32); 4] = [("ctrl", 0x11), ("alt", 0x12), ("shift", 0x10), ("win", 0x5B)];

/// Push-to-talk ignores extra modifiers, because players hold Shift or Ctrl while they talk.
pub fn is_down(name: &str, combo: &str, down: &dyn Fn(i32) -> bool) -> bool {
    let mut key = 0;
    let mut wanted = [false; 4];
    for part in combo.split('+') {
        if let Some(i) = MODS.iter().position(|m| m.0 == part) {
            wanted[i] = true;
        } else {
            key = part.parse().unwrap_or(0);
        }
    }
    key > 0 && down(key) && MODS.iter().zip(wanted).all(|((_, vk), want)| {
        if name == "ptt" { !want || down(*vk) } else { want == down(*vk) || key == *vk }
    })
}

/// Says whether a key is down now. `None` when this computer does not allow it.
#[cfg(windows)]
fn keyboard() -> Option<impl Fn(i32) -> bool> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    Some(|vk: i32| unsafe { GetAsyncKeyState(vk) as u16 & 0x8000 != 0 })
}

/// macOS asks the user once to allow this, under Input Monitoring.
#[cfg(target_os = "macos")]
fn keyboard() -> Option<impl Fn(i32) -> bool> {
    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
        fn CGPreflightListenEventAccess() -> bool;
        fn CGRequestListenEventAccess() -> bool;
    }
    unsafe { if !CGPreflightListenEventAccess() && !CGRequestListenEventAccess() { log::warn!("hotkeys: Input Monitoring is not allowed yet"); } }
    Some(|vk: i32| mac_keys(vk).iter().any(|k| unsafe { CGEventSourceKeyState(0, *k) }))
}

/// The keys of a Mac are numbered by their place on the keyboard.
#[cfg(any(target_os = "macos", test))]
fn mac_keys(vk: i32) -> &'static [u16] {
    const LETTERS: [[u16; 1]; 26] = [[0], [11], [8], [2], [14], [3], [5], [4], [34], [38], [40], [37], [46], [45], [31], [35], [12],
        [15], [1], [17], [32], [9], [13], [7], [16], [6]];
    const DIGITS: [[u16; 1]; 10] = [[29], [18], [19], [20], [21], [23], [22], [26], [28], [25]];
    const PAD: [[u16; 1]; 10] = [[82], [83], [84], [85], [86], [87], [88], [89], [91], [92]];
    const F: [[u16; 1]; 20] = [[122], [120], [99], [118], [96], [97], [98], [100], [101], [109], [103], [111], [105], [107], [113],
        [106], [64], [79], [80], [90]];
    match vk {
        0x41..=0x5A => &LETTERS[vk as usize - 0x41],
        0x30..=0x39 => &DIGITS[vk as usize - 0x30],
        0x60..=0x69 => &PAD[vk as usize - 0x60],
        0x70..=0x83 => &F[vk as usize - 0x70],
        0x10 => &[56, 60], 0x11 => &[59, 62], 0x12 => &[58, 61], 0x5B => &[55, 54],
        8 => &[51], 9 => &[48], 13 => &[36, 76], 20 => &[57], 32 => &[49], 33 => &[116], 34 => &[121], 35 => &[119], 36 => &[115],
        37 => &[123], 38 => &[126], 39 => &[124], 40 => &[125], 45 => &[114], 46 => &[117],
        186 => &[41], 187 => &[24], 188 => &[43], 189 => &[27], 190 => &[47], 191 => &[44], 192 => &[50], 219 => &[33], 220 => &[42],
        221 => &[30], 222 => &[39],
        _ => &[],
    }
}

/// Works in X11. Wayland shows the keyboard only to the window in front, so there the keys work in X11 programs only.
#[cfg(target_os = "linux")]
fn keyboard() -> Option<impl Fn(i32) -> bool> {
    struct Screen(x11_dl::xlib::Xlib, *mut x11_dl::xlib::Display);
    unsafe impl Send for Screen {} // used by one thread only
    let xlib = x11_dl::xlib::Xlib::open().map_err(|e| log::warn!("hotkeys: {e}")).ok()?;
    let display = unsafe { (xlib.XOpenDisplay)(std::ptr::null()) };
    if display.is_null() { log::warn!("hotkeys: there is no X11 display"); return None; }
    let screen = Screen(xlib, display);
    Some(move |vk: i32| {
        let Screen(xlib, display) = &screen;
        let mut keys = [0 as std::os::raw::c_char; 32];
        unsafe { (xlib.XQueryKeymap)(*display, keys.as_mut_ptr()) };
        linux_keys(vk).iter().any(|symbol| {
            let code = unsafe { (xlib.XKeysymToKeycode)(*display, *symbol as _) } as usize;
            code > 0 && keys[code / 8] as u8 >> (code % 8) & 1 == 1
        })
    })
}

/// The names that X11 gives to keys.
#[cfg(any(target_os = "linux", test))]
fn linux_keys(vk: i32) -> Vec<u32> {
    let n = vk as u32;
    match vk {
        0x41..=0x5A => vec![n + 0x20],
        0x30..=0x39 => vec![n],
        0x60..=0x69 => vec![n - 0x60 + 0xFFB0],
        0x70..=0x87 => vec![n - 0x70 + 0xFFBE],
        0x10 => vec![0xFFE1, 0xFFE2], 0x11 => vec![0xFFE3, 0xFFE4], 0x12 => vec![0xFFE9, 0xFFEA], 0x5B => vec![0xFFEB, 0xFFEC],
        8 => vec![0xFF08], 9 => vec![0xFF09], 13 => vec![0xFF0D, 0xFF8D], 20 => vec![0xFFE5], 32 => vec![0x20], 33 => vec![0xFF55],
        34 => vec![0xFF56], 35 => vec![0xFF57], 36 => vec![0xFF50], 37 => vec![0xFF51], 38 => vec![0xFF52], 39 => vec![0xFF53],
        40 => vec![0xFF54], 45 => vec![0xFF63], 46 => vec![0xFFFF],
        186 => vec![0x3B], 187 => vec![0x3D], 188 => vec![0x2C], 189 => vec![0x2D], 190 => vec![0x2E], 191 => vec![0x2F],
        192 => vec![0x60], 219 => vec![0x5B], 220 => vec![0x5C], 221 => vec![0x5D], 222 => vec![0x27],
        _ => vec![],
    }
}

pub fn start(bindings: Bindings, on: impl Fn(&str, bool) + Send + 'static) {
    std::thread::spawn(move || {
        let Some(down) = keyboard() else { return };
        let mut held: BTreeMap<String, bool> = BTreeMap::new();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(12));
            let current = bindings.lock().unwrap().clone();
            for (name, combo) in &current {
                let now = is_down(name, combo, &down);
                if held.insert(name.clone(), now).unwrap_or(false) != now {
                    on(name, now);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combinations() {
        let with = |keys: &'static [i32]| move |vk: i32| keys.contains(&vk);
        assert!(is_down("mute", "ctrl+alt+77", &with(&[0x11, 0x12, 77])));
        assert!(!is_down("mute", "ctrl+alt+77", &with(&[77])));
        assert!(!is_down("mute", "ctrl+77", &with(&[0x11, 0x10, 77])));
        assert!(is_down("ptt", "88", &with(&[0x10, 88])));
        assert!(!is_down("ptt", "", &with(&[0, 88])));
    }

    #[test]
    fn every_key_of_the_window_exists_on_mac_and_linux() {
        for vk in (0x41..=0x5A).chain(0x30..=0x39).chain(0x60..=0x69).chain(0x70..=0x83).chain(MODS.map(|m| m.1))
            .chain([8, 9, 13, 20, 32, 33, 34, 35, 36, 37, 38, 39, 40, 45, 46, 186, 187, 188, 189, 190, 191, 192, 219, 220, 221, 222]) {
            assert!(!mac_keys(vk).is_empty() && !linux_keys(vk).is_empty(), "{vk}");
        }
        assert_eq!((mac_keys(0x4D), linux_keys(0x4D)), (&[46u16][..], vec![0x6D]));
    }

    /// Run by hand while another program holds Ctrl+Alt+M.
    #[test]
    #[ignore]
    fn live_keys() {
        let down = keyboard().expect("a keyboard");
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while std::time::Instant::now() < end {
            if is_down("mute", "ctrl+alt+77", &down) { return; }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        panic!("the keys were not seen");
    }
}
