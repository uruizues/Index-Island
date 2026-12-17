use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rustfft::{num_complex::Complex32, FftPlanner};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};
use tauri::Emitter;
const N: usize = 2048;
fn bands(s: &[Complex32], rate: f32) -> [f32; 7] {
    let mut bands = [0f32; 7];
    for (i, c) in s.iter().enumerate().take(N / 2).skip(1) {
        let hz = i as f32 * rate / N as f32;
        let b = [95., 220., 480., 1050., 2400., 5600.].partition_point(|x| *x < hz);
        let amp = c.norm() * 4. / N as f32;
        bands[b] = bands[b].max(((amp.max(0.00001).log10() * 20. + 68.) / 62.).clamp(0., 1.));
    }
    bands
}
fn listen(app: &tauri::AppHandle) -> Option<()> {
    let host = cpal::default_host();
    let device = host.default_output_device()?;
    let name = device.name().ok()?;
    let cfg = device.default_output_config().ok()?;
    let rate = cfg.sample_rate().0 as f32;
    let channels = cfg.channels() as usize;
    let (tx, rx) = mpsc::sync_channel(3);
    let error = tx.clone();
    let mut block = Vec::with_capacity(N);
    // WASAPI loopback opens the render endpoint as an input stream.
    let stream = device
        .build_input_stream(
            &cfg.into(),
            move |samples: &[f32], _| {
                for frame in samples.chunks_exact(channels) {
                    block.push(frame.iter().sum::<f32>() / channels as f32);
                    if block.len() == N {
                        let _ = tx.try_send(std::mem::replace(&mut block, Vec::with_capacity(N)));
                    }
                }
            },
            move |_| {
                let _ = error.try_send(vec![]);
            },
            None,
        )
        .ok()?;
    stream.play().ok()?;
    let fft = FftPlanner::new().plan_fft_forward(N);
    let mut data = vec![Complex32::default(); N];
    let mut check = Instant::now();
    let mut active = false;
    loop {
        match rx.recv_timeout(Duration::from_millis(180)) {
            Ok(buf) if buf.len() == N => {
                for (i, x) in buf.iter().enumerate() {
                    data[i] = Complex32::new(
                        x * (0.5 - 0.5 * (i as f32 * std::f32::consts::TAU / N as f32).cos()),
                        0.,
                    )
                }
                fft.process(&mut data);
                let levels = bands(&data, rate);
                let live = levels.iter().any(|a| *a > 0.);
                if live || active {
                    let _ = app.emit("spectrum", levels);
                }
                active = live;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if active {
                    let _ = app.emit("spectrum", [0f32; 7]);
                    active = false;
                }
            }
            _ => return None,
        }
        if check.elapsed().as_secs() >= 3 {
            if host.default_output_device()?.name().ok()? != name {
                return None;
            }
            check = Instant::now();
        }
    }
}
pub fn start(app: tauri::AppHandle) {
    std::thread::spawn(move || loop {
        listen(&app);
        let _ = app.emit("spectrum", [0f32; 7]);
        std::thread::sleep(Duration::from_secs(2));
    });
}
#[test]
fn frequency() {
    let mut data = (0..N)
        .map(|i| {
            Complex32::new(
                (std::f32::consts::TAU * 32. * i as f32 / N as f32).sin(),
                0.,
            )
        })
        .collect::<Vec<_>>();
    FftPlanner::new().plan_fft_forward(N).process(&mut data);
    let levels = bands(&data, 48000.);
    assert!(levels[3] > 0.9 && levels[0] < 0.1);
}
