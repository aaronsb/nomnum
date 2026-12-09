//! cpal output: device lookup, stream setup, and the real-time callback.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};

use super::Sfx;
use super::synth::Synth;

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
    names
}

pub struct Output {
    pub stream: Stream,
    pub tx: Producer<Sfx>,
    pub volume: Arc<AtomicU32>,
    pub muted: Arc<AtomicBool>,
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

    let (tx, rx) = RingBuffer::<Sfx>::new(QUEUE);
    let vol = Arc::new(AtomicU32::new(volume.to_bits()));
    let mute = Arc::new(AtomicBool::new(muted));
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&dev, config, rx, &vol, &mute)?,
        SampleFormat::I16 => build::<i16>(&dev, config, rx, &vol, &mute)?,
        _ => return None,
    };
    stream.play().ok()?;
    Some(Output {
        stream,
        tx,
        volume: vol,
        muted: mute,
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
    mut rx: Consumer<Sfx>,
    vol: &Arc<AtomicU32>,
    mute: &Arc<AtomicBool>,
) -> Option<Stream>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = (config.channels as usize).max(1);
    let mut synth = Synth::new(config.sample_rate);
    let vol = Arc::clone(vol);
    let mute = Arc::clone(mute);
    dev.build_output_stream(
        config,
        move |data: &mut [T], _| {
            synth.volume = f32::from_bits(vol.load(Ordering::Relaxed));
            synth.muted = mute.load(Ordering::Relaxed);
            while let Ok(sfx) = rx.pop() {
                if !synth.muted {
                    synth.trigger(sfx);
                }
            }
            for frame in data.chunks_mut(channels) {
                let v = T::from_sample(synth.next_sample());
                frame.fill(v);
            }
        },
        |_err| {},
        None,
    )
    .ok()
}
