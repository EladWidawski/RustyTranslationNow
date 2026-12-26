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

#[cfg(windows)]
pub fn start(bindings: Bindings, on: impl Fn(&str, bool) + Send + 'static) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

    let down = |vk: i32| unsafe { GetAsyncKeyState(vk) as u16 & 0x8000 != 0 };
    std::thread::spawn(move || {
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

#[cfg(not(windows))]
pub fn start(_bindings: Bindings, _on: impl Fn(&str, bool) + Send + 'static) {}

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
}
