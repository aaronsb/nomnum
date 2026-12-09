//! cpal output: device lookup, stream setup, and the real-time callback.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};

use super::music::MusicCmd;
use super::synth::Synth;
use super::{Sfx, StepSound};

/// What travels over the queue to the callback.
#[derive(Clone, Copy, Debug)]
pub enum Event {
    Sfx(Sfx),
    Step(StepSound),
    Music(MusicCmd),
}

/// Flags the callback reads each buffer.
pub struct Flags {
    pub volume: AtomicU32,
    pub muted: AtomicBool,
    pub music_muted: AtomicBool,
    pub ambience_muted: AtomicBool,
    pub sfx_muted: AtomicBool,
}

impl Flags {
    /// Volume and master mute as given, every other sound on.
    pub fn new(volume: f32, muted: bool) -> Flags {
        Flags {
            volume: AtomicU32::new(volume.to_bits()),
            muted: AtomicBool::new(muted),
            music_muted: AtomicBool::new(false),
            ambience_muted: AtomicBool::new(false),
            sfx_muted: AtomicBool::new(false),
        }
    }
}

const QUEUE: usize = 64;

/// While alive, stderr points at /dev/null (ALSA prints to it when
/// probing devices). Restores stderr on drop.
struct QuietStderr {
    #[cfg(unix)]
    saved: i32,
}

#[cfg(unix)]
unsafe extern "C" {
    fn dup(fd: i32) -> i32;
    fn dup2(old: i32, new: i32) -> i32;
    fn close(fd: i32) -> i32;
}

impl QuietStderr {
    fn new() -> QuietStderr {
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            // SAFETY: plain fd juggling on fd 2; failures leave stderr untouched.
            unsafe {
                let saved = dup(2);
                if saved >= 0
                    && let Ok(null) = std::fs::OpenOptions::new().write(true).open("/dev/null")
                {
                    dup2(null.as_raw_fd(), 2);
                }
                QuietStderr { saved }
            }
        }
        #[cfg(not(unix))]
        QuietStderr {}
    }
}

impl Drop for QuietStderr {
    fn drop(&mut self) {
        #[cfg(unix)]
        // SAFETY: restores the fd saved in `new`.
        unsafe {
            if self.saved >= 0 {
                dup2(self.saved, 2);
                close(self.saved);
            }
        }
    }
}

fn device_name(d: &Device) -> String {
    d.description()
        .map(|desc| desc.name().to_string())
        .unwrap_or_else(|_| d.to_string())
}

pub fn list_devices() -> Vec<String> {
    let _q = QuietStderr::new();
    let host = cpal::default_host();
    let mut names: Vec<String> = Vec::new();
    if let Some(d) = host.default_output_device() {
        names.push(device_name(&d));
    }
    if let Ok(devs) = host.output_devices() {
        for d in devs {
            let n = device_name(&d);
            if !names.contains(&n) {
                names.push(n);
            }
        }
    }
    friendly_devices(names)
}

/// ALSA reports its plugins and helpers as output devices. None of them
/// is a place a player would choose to hear the game, and JACK fails
/// without a running server.
const NOT_OUTPUTS: [&str; 6] = [
    "Discard all samples",
    "Rate Converter Plugin",
    "Plugin ",
    "Open Sound System",
    "JACK Audio Connection Kit",
    "Default ALSA Output",
];

/// Keep the first name (the default device), sound servers and real
/// outputs. A bare card name is dropped when the list also names its
/// ports ("Card, Port"), which say more.
fn friendly_devices(names: Vec<String>) -> Vec<String> {
    let has_ports = |card: &str| {
        let prefix = format!("{card}, ");
        names.iter().any(|n| n.starts_with(&prefix))
    };
    names
        .iter()
        .enumerate()
        .filter(|(i, n)| *i == 0 || !(NOT_OUTPUTS.iter().any(|p| n.starts_with(p)) || has_ports(n)))
        .map(|(_, n)| n.clone())
        .collect()
}

pub struct Output {
    pub stream: Stream,
    pub tx: Producer<Event>,
    pub flags: Arc<Flags>,
    pub name: String,
}

pub fn open(device: Option<&str>, volume: f32, muted: bool) -> Option<Output> {
    let _q = QuietStderr::new();
    let host = cpal::default_host();
    let dev = device
        .and_then(|want| host.output_devices().ok()?.find(|d| device_name(d) == want))
        .or_else(|| host.default_output_device())?;
    let name = device_name(&dev);
    let (config, format) = pick_config(&dev)?;

    let (tx, rx) = RingBuffer::<Event>::new(QUEUE);
    let flags = Arc::new(Flags::new(volume, muted));
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&dev, config, rx, &flags)?,
        SampleFormat::I16 => build::<i16>(&dev, config, rx, &flags)?,
        _ => return None,
    };
    stream.play().ok()?;
    Some(Output {
        stream,
        tx,
        flags,
        name,
    })
}

fn pick_config(dev: &Device) -> Option<(StreamConfig, SampleFormat)> {
    let ok = |f: SampleFormat| matches!(f, SampleFormat::F32 | SampleFormat::I16);
    if let Ok(def) = dev.default_output_config()
        && ok(def.sample_format())
    {
        return Some((def.config(), def.sample_format()));
    }
    let mut best: Option<cpal::SupportedStreamConfig> = None;
    for range in dev.supported_output_configs().ok()? {
        if !ok(range.sample_format()) {
            continue;
        }
        let cfg = range
            .try_with_sample_rate(44_100)
            .unwrap_or_else(|| range.with_max_sample_rate());
        let better = best.as_ref().is_none_or(|b| {
            b.sample_format() != SampleFormat::F32 && cfg.sample_format() == SampleFormat::F32
        });
        if better {
            best = Some(cfg);
        }
    }
    best.map(|c| (c.config(), c.sample_format()))
}

fn build<T>(
    dev: &Device,
    config: StreamConfig,
    mut rx: Consumer<Event>,
    flags: &Arc<Flags>,
) -> Option<Stream>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = (config.channels as usize).max(1);
    let mut synth = Synth::new(config.sample_rate);
    let flags = Arc::clone(flags);
    dev.build_output_stream(
        config,
        move |data: &mut [T], _| fill(&mut synth, &mut rx, &flags, data, channels),
        |_err| {},
        None,
    )
    .ok()
}

/// The body of the real-time callback: read the flags, drain the queue,
/// fill the buffer. No locks, no allocation.
pub fn fill<T>(
    synth: &mut Synth,
    rx: &mut Consumer<Event>,
    flags: &Flags,
    data: &mut [T],
    channels: usize,
) where
    T: SizedSample + FromSample<f32>,
{
    synth.volume = f32::from_bits(flags.volume.load(Ordering::Relaxed));
    synth.muted = flags.muted.load(Ordering::Relaxed);
    synth.music_muted = flags.music_muted.load(Ordering::Relaxed);
    synth.ambience_muted = flags.ambience_muted.load(Ordering::Relaxed);
    synth.sfx_muted = flags.sfx_muted.load(Ordering::Relaxed);
    while let Ok(ev) = rx.pop() {
        match ev {
            Event::Sfx(sfx) => {
                if !synth.muted {
                    synth.trigger(sfx);
                }
            }
            Event::Step(step) => {
                if !synth.muted {
                    synth.trigger_step(step);
                }
            }
            Event::Music(cmd) => synth.music_command(cmd),
        }
    }
    for frame in data.chunks_mut(channels) {
        let v = T::from_sample(synth.next_sample());
        frame.fill(v);
    }
}

/// Counts the allocations each thread makes, so a test can check that
/// the callback path makes none.
#[cfg(test)]
mod alloc_count {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    thread_local! {
        static ALLOCS: Cell<u64> = const { Cell::new(0) };
    }

    struct Counting;

    // SAFETY: every call forwards to the system allocator unchanged;
    // the count is a thread-local with no destructor, which never
    // allocates. `realloc` and `alloc_zeroed` default to `alloc`.
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let _ = ALLOCS.try_with(|c| c.set(c.get() + 1));
            // SAFETY: the caller upholds `alloc`'s contract.
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            // SAFETY: the caller upholds `dealloc`'s contract.
            unsafe { System.dealloc(ptr, layout) }
        }
    }

    #[global_allocator]
    static COUNTING: Counting = Counting;

    /// Allocations made on this thread so far.
    pub fn count() -> u64 {
        ALLOCS.with(|c| c.get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Track;
    use crate::audio::music::Now;

    #[test]
    fn counter_sees_allocations() {
        let before = alloc_count::count();
        let v = std::hint::black_box(vec![1u8; 64]);
        assert!(alloc_count::count() > before);
        drop(v);
    }

    /// Drive the callback body through title, a level's tunes and
    /// ambience, Hurry, pause, the reflect cue, effects and a stream of
    /// step sounds, with the music and the ambience muted for a while,
    /// and count allocations.
    #[test]
    fn callback_allocates_nothing() {
        const SR: u32 = 8_000;
        const FRAMES: usize = 256;
        let mut synth = Synth::new(SR);
        let (mut tx, mut rx) = RingBuffer::<Event>::new(QUEUE);
        let flags = Flags::new(0.8, false);
        let mut buf = vec![0.0f32; FRAMES * 2];
        let buffers = SR as usize * 300 / FRAMES;
        let at = |secs: usize| secs * SR as usize / FRAMES;
        let mut allocs = 0;
        let mut seen = Vec::new();
        let mut reflected = false;
        let mut stepped = 0;
        for i in 0..buffers {
            flags
                .music_muted
                .store((at(140)..at(170)).contains(&i), Ordering::Relaxed);
            flags
                .ambience_muted
                .store((at(160)..at(190)).contains(&i), Ordering::Relaxed);
            for k in 0..3 {
                let step = crate::audio::StepSound::ALL[(i + k) % 8];
                tx.push(Event::Step(step)).unwrap();
            }
            let cmd = match i {
                0 => Some(MusicCmd::Play(Track::Title)),
                n if n == at(5) => Some(MusicCmd::Play(Track::Play(7))),
                n if n == at(20) => Some(MusicCmd::Hurry(true)),
                n if n == at(30) => Some(MusicCmd::Pause(true)),
                n if n == at(32) => Some(MusicCmd::Pause(false)),
                n if n == at(60) => Some(MusicCmd::Hurry(false)),
                n if n == at(100) => Some(MusicCmd::Reflect(true)),
                n if n == at(115) => Some(MusicCmd::Reflect(false)),
                n if n == at(200) => Some(MusicCmd::Play(Track::Play(8))),
                _ => None,
            };
            if let Some(cmd) = cmd {
                tx.push(Event::Music(cmd)).unwrap();
            }
            if i % 50 == 0 {
                tx.push(Event::Sfx(crate::audio::Sfx::ALL[i / 50 % 8]))
                    .unwrap();
            }
            let before = alloc_count::count();
            fill(&mut synth, &mut rx, &flags, &mut buf, 2);
            allocs += alloc_count::count() - before;
            stepped = stepped.max(synth.steps_sounding());
            reflected |= synth.music_reflecting();
            let now = synth.music_now();
            if !seen.contains(&now) {
                seen.push(now);
            }
        }
        assert_eq!(allocs, 0, "the callback allocated");
        assert!(stepped > 0, "no step sound played");
        assert!(reflected, "the reflect cue never played");
        assert!(seen.contains(&Now::Title) && seen.contains(&Now::Ambient));
        let tunes = seen.iter().filter(|n| matches!(n, Now::Tune(_))).count();
        assert!(tunes >= 2, "{seen:?}");
    }

    /// The list cpal reported on a PipeWire desktop with HDMI and USB
    /// outputs, trimmed.
    #[test]
    fn device_list_drops_alsa_plugins_and_bare_cards() {
        let raw = [
            "Default Audio Device",
            "Discard all samples (playback) or generate zero samples (capture)",
            "Rate Converter Plugin Using Speex Resampler",
            "JACK Audio Connection Kit",
            "Open Sound System",
            "PipeWire Sound Server",
            "PulseAudio Sound Server",
            "Plugin for channel upmix (4,6,8)",
            "Default ALSA Output (currently PipeWire Media Server)",
            "HDA ATI HDMI, HDMI 0",
            "HDA ATI HDMI",
            "USB Webcam",
            "USB Headset, USB Audio",
            "USB Headset",
        ];
        let kept = friendly_devices(raw.iter().map(|s| s.to_string()).collect());
        assert_eq!(
            kept,
            [
                "Default Audio Device",
                "PipeWire Sound Server",
                "PulseAudio Sound Server",
                "HDA ATI HDMI, HDMI 0",
                "USB Webcam",
                "USB Headset, USB Audio",
            ]
        );
    }
}
