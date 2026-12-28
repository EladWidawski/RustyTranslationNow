//! On Linux the app makes its own virtual microphone, with the sound server that is already there
//! (PulseAudio, or PipeWire in its place). It stays until the user logs out, so that Discord does not
//! lose it when the app closes. On Windows and Mac a driver has this part.

/// What the sound server shows. Without spaces, because its two kinds read quotation marks differently.
pub const OUTPUT: &str = "Rusty-Cable";
pub const MICROPHONE: &str = "Rusty-Mic";

/// Makes the virtual microphone when it is missing.
#[cfg(target_os = "linux")]
pub fn ensure() -> anyhow::Result<()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let has = |kind: &str, name: &str| -> anyhow::Result<bool> {
        Ok(pactl(&["list", "short", kind])?.lines().any(|l| l.split('\t').nth(1) == Some(name)))
    };
    if !has("sinks", "rusty_cable")? {
        pactl(&["load-module", "module-null-sink", "sink_name=rusty_cable", "rate=48000", "channels=2",
                &format!("sink_properties=device.description={OUTPUT}")])?;
    }
    if !has("sources", "rusty_mic")? {
        pactl(&["load-module", "module-remap-source", "source_name=rusty_mic", "master=rusty_cable.monitor",
                &format!("source_properties=device.description={MICROPHONE}")])?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn pactl(arguments: &[&str]) -> anyhow::Result<String> {
    use anyhow::Context;
    let out = std::process::Command::new("pactl").args(arguments).env("LC_ALL", "C").output().context("pactl")?;
    if !out.status.success() { anyhow::bail!("pactl: {}", String::from_utf8_lossy(&out.stderr).trim()); }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(not(target_os = "linux"))]
pub fn ensure() -> anyhow::Result<()> {
    Ok(())
}

/// For places where the missing microphone is reported anyway.
pub fn prepare() {
    if let Err(e) = ensure() { log::error!("the virtual microphone: {e:#}"); }
}

/// These need a computer with sound, so they run only when they are asked for.
#[cfg(all(test, not(windows)))]
mod tests {
    use crate::audio::{self, Want};

    #[test]
    #[ignore]
    fn live_sound_reaches_the_virtual_microphone() {
        super::ensure().unwrap();
        super::ensure().unwrap(); // a second time changes nothing
        let (ins, outs) = (audio::list(true), audio::list(false));
        assert_eq!(outs.iter().filter(|d| d.cable).count(), 1, "{outs:?}");
        assert_eq!(ins.iter().filter(|d| d.cable).count(), 1, "{ins:?}");
        assert!(ins.iter().all(|d| !d.name.starts_with("Monitor of")), "{ins:?}");
        let result = crate::check::passes_through(Want::Cable, Want::Cable);
        assert_eq!(result.status, "ok", "{result:?} {ins:?} {outs:?}");
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn live_what_the_headphones_play_is_heard() {
        use crate::audio::{Input, Output};
        let (mut out, mut ear) = (Output::open(Want::Named("")).unwrap(), Input::loopback("").unwrap());
        let (mut at, mut heard) = (0usize, vec![]);
        for _ in 0..600 {
            while out.hungry() {
                let part: Vec<f32> = (0..out.rate / 100).map(|i| 0.2 * (std::f32::consts::TAU * 440.0 * (at + i) as f32 / out.rate as f32).sin()).collect();
                at = (at + part.len()) % out.rate;
                out.write(&part);
            }
            ear.read(&mut heard);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let last = &heard[heard.len().saturating_sub(ear.rate / 3)..];
        assert!(crate::dsp::tone_share(last, ear.rate, 440.0) > 0.5, "{} samples", heard.len());
    }

    #[test]
    #[ignore]
    fn live_a_key_is_kept_and_removed() {
        use crate::settings::{key, set_key};
        set_key("self-test", "a value").unwrap();
        assert_eq!(key("self-test"), "a value");
        set_key("self-test", "").unwrap();
        assert_eq!(key("self-test"), "");
    }

    /// Every change of a device in the settings closes and opens the sound, so this must never wait.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn live_opens_and_closes_many_times() {
        super::ensure().unwrap();
        // A sound server that rests needs up to two seconds to wake.
        for n in 0..20 {
            let start = std::time::Instant::now();
            let result = crate::check::passes_through(Want::Cable, Want::Cable);
            assert_eq!(result.status, "ok", "{n}: {result:?}");
            println!("{n}: {:.2} s", start.elapsed().as_secs_f32());
            assert!(start.elapsed().as_secs_f32() < 4.0, "{n}: slow");
        }
    }
}
