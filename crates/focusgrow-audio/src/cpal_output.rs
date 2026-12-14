use crate::synth::SAMPLE_RATE;
use crate::SharedAudioState;
use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, StreamConfig};
#[cfg(not(windows))]
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[cfg(not(windows))]
use std::process::Child;

/// Cross-platform `cpal` audio output worker (CoreAudio on macOS, WASAPI on Windows, ALSA/Pulse on Linux).
pub(crate) struct CpalWorker {
    stop_flag: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl CpalWorker {
    #[allow(dead_code)]
    pub fn spawn(shared: Arc<Mutex<SharedAudioState>>) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop_flag);
        let join = thread::Builder::new()
            .name("focusgrow-cpal".to_string())
            .spawn(move || {
                run_cpal_loop(shared, stop_clone);
            })
            .ok();
        Self { stop_flag, join }
    }
}

impl Drop for CpalWorker {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

fn run_cpal_loop(shared: Arc<Mutex<SharedAudioState>>, stop: Arc<AtomicBool>) {
    while !stop.load(Ordering::Relaxed) {
        if try_cpal_session(&shared, &stop).is_err() {
            thread::sleep(Duration::from_millis(500));
        }
    }
}

fn try_cpal_session(shared: &Arc<Mutex<SharedAudioState>>, stop: &Arc<AtomicBool>) -> Result<()> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| anyhow!("no default output audio device available"))?;
    let active_name = device.name().unwrap_or_default();
    let default_cfg = device.default_output_config()?;
    let sample_format = default_cfg.sample_format();
    let config: StreamConfig = default_cfg.into();

    let stream_broken = Arc::new(AtomicBool::new(false));
    let stream_broken_cb = Arc::clone(&stream_broken);

    let stream = match sample_format {
        SampleFormat::F32 => {
            build_stream::<f32>(&device, &config, Arc::clone(shared), stream_broken_cb)?
        }
        SampleFormat::I16 => {
            build_stream::<i16>(&device, &config, Arc::clone(shared), stream_broken_cb)?
        }
        SampleFormat::U16 => {
            build_stream::<u16>(&device, &config, Arc::clone(shared), stream_broken_cb)?
        }
        other => return Err(anyhow!("unsupported cpal sample format: {other:?}")),
    };

    stream.play()?;

    let mut last_dev_check = std::time::Instant::now();
    while !stop.load(Ordering::Relaxed) && !stream_broken.load(Ordering::Relaxed) {
        if last_dev_check.elapsed() >= Duration::from_millis(800) {
            last_dev_check = std::time::Instant::now();
            if let Some(cur_dev) = host.default_output_device() {
                let cur_name = cur_dev.name().unwrap_or_default();
                if !cur_name.is_empty() && !active_name.is_empty() && cur_name != active_name {
                    // Default output device changed; reconnect cleanly.
                    break;
                }
            }
        }
        thread::sleep(Duration::from_millis(60));
    }

    drop(stream);
    Ok(())
}

/// Linearly resamples 44.1 kHz stereo synth output to arbitrary host sample rate & channel layout.
struct StereoResampler {
    ratio: f64,
    phase: f64,
    prev_l: f32,
    prev_r: f32,
    next_l: f32,
    next_r: f32,
    primed: bool,
    scratch: Vec<f32>,
}

impl StereoResampler {
    fn new(output_sample_rate: u32) -> Self {
        let ratio = (SAMPLE_RATE as f64) / (output_sample_rate.max(1) as f64);
        Self {
            ratio,
            phase: 0.0,
            prev_l: 0.0,
            prev_r: 0.0,
            next_l: 0.0,
            next_r: 0.0,
            primed: false,
            scratch: Vec::new(),
        }
    }

    fn render_into<T>(&mut self, out: &mut [T], channels: usize, shared: &Mutex<SharedAudioState>)
    where
        T: Sample + FromSample<f32>,
    {
        let ch = channels.max(1);
        let out_frames = out.len() / ch;
        if out_frames == 0 {
            return;
        }

        let Ok(mut guard) = shared.lock() else {
            out.fill(T::EQUILIBRIUM);
            return;
        };

        if guard.synth.is_idle() {
            out.fill(T::EQUILIBRIUM);
            return;
        }

        // Fast path: host runs at exact 44.1 kHz
        if (self.ratio - 1.0).abs() < 1e-4 {
            let need = out_frames * 2;
            if self.scratch.len() < need {
                self.scratch.resize(need, 0.0);
            }
            guard.synth.render_stereo(&mut self.scratch[..need]);
            write_channels(out, &self.scratch[..need], ch);
            return;
        }

        // Resampled path (e.g. macOS CoreAudio 48 kHz)
        if !self.primed {
            let mut init = [0.0f32; 4];
            guard.synth.render_stereo(&mut init);
            self.prev_l = init[0];
            self.prev_r = init[1];
            self.next_l = init[2];
            self.next_r = init[3];
            self.phase = 0.0;
            self.primed = true;
        }

        let total_adv = self.phase + (out_frames as f64) * self.ratio;
        let src_needed = (total_adv.floor() as usize).saturating_add(2);
        let need_samples = src_needed * 2;
        if self.scratch.len() < need_samples {
            self.scratch.resize(need_samples, 0.0);
        }
        guard.synth.render_stereo(&mut self.scratch[..need_samples]);

        let mut src_idx = 0usize;
        for f in 0..out_frames {
            let t = self.phase as f32;
            let l = self.prev_l + (self.next_l - self.prev_l) * t;
            let r = self.prev_r + (self.next_r - self.prev_r) * t;
            write_frame(&mut out[f * ch..(f + 1) * ch], l, r);

            self.phase += self.ratio;
            while self.phase >= 1.0 {
                self.phase -= 1.0;
                self.prev_l = self.next_l;
                self.prev_r = self.next_r;
                if src_idx * 2 + 1 < need_samples {
                    self.next_l = self.scratch[src_idx * 2];
                    self.next_r = self.scratch[src_idx * 2 + 1];
                    src_idx += 1;
                }
            }
        }
    }
}

#[inline]
fn write_channels<T>(out: &mut [T], stereo: &[f32], ch: usize)
where
    T: Sample + FromSample<f32>,
{
    let frames = (out.len() / ch).min(stereo.len() / 2);
    for f in 0..frames {
        let l = stereo[f * 2];
        let r = stereo[f * 2 + 1];
        write_frame(&mut out[f * ch..(f + 1) * ch], l, r);
    }
}

#[inline]
fn write_frame<T>(frame: &mut [T], l: f32, r: f32)
where
    T: Sample + FromSample<f32>,
{
    match frame.len() {
        0 => {}
        1 => frame[0] = T::from_sample(0.5 * (l + r)),
        _ => {
            frame[0] = T::from_sample(l);
            frame[1] = T::from_sample(r);
            for extra in &mut frame[2..] {
                *extra = T::EQUILIBRIUM;
            }
        }
    }
}

fn build_stream<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    shared: Arc<Mutex<SharedAudioState>>,
    broken: Arc<AtomicBool>,
) -> Result<cpal::Stream>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let mut resampler = StereoResampler::new(config.sample_rate.0);
    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            resampler.render_into(data, channels, &shared);
        },
        move |_err| {
            broken.store(true, Ordering::Relaxed);
        },
        None,
    )?;
    Ok(stream)
}

#[cfg(not(windows))]
static ACTIVE_CUSTOM_CHILD: Mutex<Option<Child>> = Mutex::new(None);

/// Immediately stops any active custom audio playback on non-Windows platforms.
#[cfg(not(windows))]
pub fn stop_custom_audio() {
    if let Ok(mut slot) = ACTIVE_CUSTOM_CHILD.lock() {
        if let Some(mut child) = slot.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Plays a user-selected custom audio file using the OS native audio utility (`afplay` on macOS).
#[cfg(not(windows))]
pub fn play_custom_audio_file(path: &Path) {
    stop_custom_audio();
    if !path.exists() {
        return;
    }
    #[cfg(target_os = "macos")]
    let spawn_res = std::process::Command::new("afplay").arg(path).spawn();

    #[cfg(not(target_os = "macos"))]
    let spawn_res = std::process::Command::new("paplay")
        .arg(path)
        .spawn()
        .or_else(|_| std::process::Command::new("aplay").arg(path).spawn());

    if let Ok(child) = spawn_res {
        if let Ok(mut slot) = ACTIVE_CUSTOM_CHILD.lock() {
            *slot = Some(child);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::SynthBank;
    use focusgrow_core::AmbientConfig;

    #[test]
    fn resampler_handles_48khz_output_cleanly() {
        let mut cfg = AmbientConfig::default();
        cfg.master_volume = 80;
        let mut synth = SynthBank::new(&cfg);
        synth.apply_config(&cfg, true, false);
        let shared = Mutex::new(SharedAudioState { synth });
        let mut resampler = StereoResampler::new(48_000);
        let mut buf = vec![0.0f32; 960 * 2];
        resampler.render_into(&mut buf, 2, &shared);
        assert!(buf.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    }
}
