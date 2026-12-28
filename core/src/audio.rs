//! Sound devices. Callbacks only copy to and from lock-free rings, so nothing can stall them.
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::Arc;

use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Device {
    pub name: String,
    pub default: bool,
    pub cable: bool,
}

/// What Windows shows after its own part of the name, in brackets. Renaming a device does not change it.
pub const CABLE_DRIVER: &str = "VB-Audio Virtual Cable";

/// The driver decides, because the user may rename the device. The names that VB-CABLE
/// installs with are a second way to know it. On a Mac it can also be BlackHole, and on Linux it is our own.
pub fn is_cable(name: &str, driver: &str) -> bool {
    let n = name.to_lowercase();
    let known = CABLE_DRIVER.to_lowercase();
    driver.to_lowercase().contains(&known) || n.contains(&known)
        || n.contains("cable input") || n.contains("cable output") || n.contains("cable in ")
        || n == "vb-cable" || n.starts_with("blackhole ") || n == "rusty-cable" || n == "rusty-mic"
}

/// Linux shows what each output plays as one more microphone. The user's voice is never recorded from there.
fn is_monitor(d: &cpal::Device) -> bool {
    cfg!(target_os = "linux") && d.id().is_ok_and(|i| i.to_string().ends_with(".monitor"))
}

fn name_of(d: &cpal::Device) -> (String, String) {
    d.description().map(|x| (x.name().to_string(), x.driver().unwrap_or("").to_string())).unwrap_or_default()
}

fn find_all(input: bool) -> Vec<(cpal::Device, Device)> {
    let host = cpal::default_host();
    let default = if input { host.default_input_device() } else { host.default_output_device() };
    let default = default.map(|d| name_of(&d).0).unwrap_or_default();
    let list: Vec<cpal::Device> = if input {
        host.input_devices().map(|d| d.collect()).unwrap_or_default()
    } else {
        host.output_devices().map(|d| d.collect()).unwrap_or_default()
    };
    list.into_iter().filter(|d| !input || !is_monitor(d)).filter_map(|d| {
        let (name, driver) = name_of(&d);
        (!name.is_empty()).then(|| {
            let info = Device { default: name == default, cable: is_cable(&name, &driver), name };
            (d, info)
        })
    }).collect()
}

pub fn list(input: bool) -> Vec<Device> {
    find_all(input).into_iter().map(|(_, i)| i).collect()
}

/// Which device to use. An empty name means the default, but never the virtual cable:
/// recording our own output would loop forever, also when a settings file asks for it.
pub fn choose(devices: &[Device], name: &str) -> Option<usize> {
    if !name.is_empty() {
        return devices.iter().position(|d| d.name == name && !d.cable);
    }
    devices.iter().position(|d| d.default && !d.cable).or_else(|| devices.iter().position(|d| !d.cable))
}

/// The side of VB-CABLE that apps play into; Discord records from the other side.
pub fn cable_playback(devices: &[Device]) -> Option<usize> {
    devices.iter().position(|d| d.cable && !d.name.to_lowercase().contains("16ch"))
}

pub fn cable_recording(devices: &[Device]) -> Option<usize> {
    devices.iter().position(|d| d.cable)
}

/// The output that calls hear: the chosen one, or the cable. A choice that was saved before
/// the cable was renamed still means the cable.
pub fn virtual_output(devices: &[Device], name: &str) -> Option<usize> {
    if name.is_empty() {
        return cable_playback(devices);
    }
    devices.iter().position(|d| d.name == name)
        .or_else(|| is_cable(name, "").then(|| cable_playback(devices)).flatten())
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Want<'a> {
    Named(&'a str),
    Cable,
    /// The output that calls hear.
    Virtual(&'a str),
}

fn pick(input: bool, want: Want) -> Result<(cpal::Device, String)> {
    let mut all = find_all(input);
    let infos: Vec<Device> = all.iter().map(|(_, i)| i.clone()).collect();
    let index = match want {
        Want::Named(n) => choose(&infos, n),
        Want::Cable if input => cable_recording(&infos),
        Want::Cable => cable_playback(&infos),
        Want::Virtual(n) => virtual_output(&infos, n),
    };
    let missing = match (want, input) {
        (Want::Cable | Want::Virtual(_), _) => "no_cable",
        (_, true) => "no_mic",
        _ => "no_output",
    };
    let (device, info) = all.swap_remove(index.ok_or_else(|| anyhow!(missing))?);
    Ok((device, info.name))
}

/// The sound servers of Linux keep up to two seconds in reserve unless they are asked for less.
fn prompt(format: cpal::SupportedStreamConfig) -> cpal::StreamConfig {
    let mut config = format.config();
    if cfg!(target_os = "linux") && cpal::default_host().id().name() == "PulseAudio" {
        config.buffer_size = cpal::BufferSize::Fixed(config.sample_rate / 50);
    }
    config
}

/// A stream of a device, closed when dropped. On Linux closing waits for the sound server, and a call does not wait for that.
struct Open(Option<cpal::Stream>);

impl Drop for Open {
    fn drop(&mut self) {
        let stream = self.0.take();
        #[cfg(target_os = "linux")]
        std::thread::spawn(move || drop(stream));
        #[cfg(not(target_os = "linux"))]
        drop(stream);
    }
}

pub struct Input {
    _stream: Open,
    ring: rtrb::Consumer<f32>,
    pub rate: usize,
    pub name: String,
    alive: Arc<AtomicBool>,
}

impl Input {
    pub fn open(want: Want) -> Result<Self> {
        let (device, name) = pick(true, want)?;
        let config = prompt(device.default_input_config()?);
        Self::build(device, name, config)
    }

    /// What this output device is playing.
    pub fn loopback(output: &str) -> Result<Self> {
        let (device, name) = pick(false, Want::Named(output))?;
        #[cfg(target_os = "linux")]
        {
            let wanted = format!("{}.monitor", device.id()?);
            let monitor = cpal::default_host().input_devices()?.find(|d| d.id().is_ok_and(|i| i.to_string() == wanted))
                .ok_or_else(|| anyhow!("no_output"))?;
            let config = prompt(monitor.default_input_config()?);
            return Self::build(monitor, name, config);
        }
        #[cfg(not(target_os = "linux"))]
        {
        let config = device.default_output_config()?.config();
        Self::build(device, name, config)
        }
    }

    fn build(device: cpal::Device, name: String, config: cpal::StreamConfig) -> Result<Self> {
        let (rate, channels) = (config.sample_rate as usize, config.channels as usize);
        let (mut tx, ring) = rtrb::RingBuffer::new(rate / 2);
        let alive = Arc::new(AtomicBool::new(true));
        let dead = alive.clone();
        let used = channels.clamp(1, 2);
        let stream = device.build_input_stream(config, move |data: &[f32], _: &_| {
            for frame in data.chunks_exact(channels) {
                let _ = tx.push(frame[..used].iter().sum::<f32>() / used as f32);
            }
        }, move |e| on_error(&dead, e), None)?;
        stream.play()?;
        Ok(Self { _stream: Open(Some(stream)), ring, rate, name, alive })
    }

    pub fn read(&mut self, out: &mut Vec<f32>) {
        while let Ok(v) = self.ring.pop() {
            out.push(v);
        }
    }

    pub fn alive(&self) -> bool {
        self.alive.load(Relaxed)
    }
}

fn on_error(alive: &AtomicBool, e: cpal::Error) {
    // An overrun is only a glitch; everything else ends the stream. A dead stream may repeat itself.
    if !matches!(e.kind(), cpal::ErrorKind::Xrun) && alive.swap(false, Relaxed) {
        log::warn!("sound stream: {e}");
    }
}

pub struct Output {
    _stream: Open,
    ring: rtrb::Producer<f32>,
    capacity: usize,
    pub rate: usize,
    pub name: String,
    alive: Arc<AtomicBool>,
    block: Arc<AtomicUsize>,
}

impl Output {
    pub fn open(want: Want) -> Result<Self> {
        let (device, name) = pick(false, want)?;
        let config = prompt(device.default_output_config()?);
        let (rate, channels) = (config.sample_rate as usize, config.channels as usize);
        let capacity = rate / 2;
        let (ring, mut rx) = rtrb::RingBuffer::new(capacity);
        let alive = Arc::new(AtomicBool::new(true));
        let dead = alive.clone();
        let block = Arc::new(AtomicUsize::new(0));
        let largest = block.clone();
        let stream = device.build_output_stream(config, move |data: &mut [f32], _: &_| {
            largest.fetch_max(data.len() / channels, Relaxed);
            for frame in data.chunks_exact_mut(channels) {
                let v = rx.pop().unwrap_or(0.0);
                for (i, slot) in frame.iter_mut().enumerate() {
                    *slot = if i < 2 { v } else { 0.0 };
                }
            }
        }, move |e| on_error(&dead, e), None)?;
        stream.play()?;
        Ok(Self { _stream: Open(Some(stream)), ring, capacity, rate, name, alive, block })
    }

    /// True while the ring holds less than the device may take before we run again.
    pub fn hungry(&self) -> bool {
        let queued = self.capacity - self.ring.slots();
        let block = self.block.load(Relaxed);
        queued < (self.rate / 50).max(block + self.rate / 100).min(self.capacity * 3 / 4)
    }

    /// For a device that does not set the pace: keeps a small reserve, because no two devices run equally fast.
    /// Only silence is ever added or left out.
    pub fn follow(&mut self, x: &[f32]) {
        let queued = self.capacity - self.ring.slots();
        let silent = x.iter().all(|v| v.abs() < 1e-3);
        if queued == 0 {
            let reserve = (self.rate / 25).max(self.block.load(Relaxed) * 2).min(self.capacity / 2);
            self.write(&vec![0.0; reserve]);
        } else if silent && queued > self.rate / 6 {
            return;
        }
        self.write(x);
    }

    pub fn write(&mut self, x: &[f32]) {
        for v in x {
            if self.ring.push(*v).is_err() {
                break;
            }
        }
    }

    pub fn alive(&self) -> bool {
        self.alive.load(Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(name: &str, default: bool) -> Device {
        Device { name: name.into(), default, cable: is_cable(name, "") }
    }

    #[test]
    fn never_picks_the_cable_as_microphone_or_the_16_channel_side() {
        let d = [dev("CABLE Output (VB-Audio Virtual Cable)", true), dev("Mic", false)];
        assert_eq!(choose(&d, ""), Some(1));
        assert_eq!(choose(&d, "gone"), None);
        assert_eq!(cable_recording(&d), Some(0));
        let d = [dev("Speakers", true), dev("CABLE In 16ch (VB-Audio)", false), dev("CABLE Input (VB-Audio)", false)];
        assert_eq!(cable_playback(&d), Some(2));
        assert_eq!(cable_playback(&d[..2]), None);
    }

    #[test]
    fn finds_the_cable_after_it_was_renamed() {
        let named = |name: &str, driver: &str| Device { name: name.into(), default: false, cable: is_cable(name, driver) };
        let ins = [named("Rusty Mic", "VB-Audio Virtual Cable"), named("Microphone (USB)", "USB")];
        assert_eq!((cable_recording(&ins), choose(&ins, ""), choose(&ins, "Rusty Mic")), (Some(0), Some(1), None));
        let outs = [named("Speakers (USB)", "USB"), named("CABLE In 16ch", "VB-Audio Virtual Cable"),
                    named("Rusty Cable (VB-Audio Virtual Cable)", "")];
        assert_eq!(cable_playback(&outs), Some(2));
        // Chosen by hand before the rename.
        assert_eq!(virtual_output(&outs, "CABLE Input (VB-Audio Virtual Cable)"), Some(2));
        assert_eq!(virtual_output(&outs, "Speakers (USB)"), Some(0));
        assert_eq!(virtual_output(&outs, "gone"), None);
        assert!(!is_cable("VoiceMeeter Input (VB-Audio VoiceMeeter VAIO)", "VB-Audio VoiceMeeter VAIO"));
    }
}
