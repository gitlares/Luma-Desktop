//! Original short air sound, synthesized on demand. No background audio process.
use gpui::App;
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn puff() -> Vec<u8> {
    let mut state = 0x72192u32;
    let (mut low, mut high) = (0f32, 0f32);
    const FRAMES: usize = 16_152;
    let mut samples = Vec::with_capacity(FRAMES * 2);
    for i in 0..FRAMES {
        let t = i as f32 / FRAMES as f32;
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = state as f32 / u32::MAX as f32 - 0.5;
        low += (noise - low) * (0.31 - 0.25 * t);
        high += (low - high) * 0.045;
        let envelope = (t * 18.).min(1.) * (1. - t).powi(3);
        let pulse = (std::f32::consts::TAU * (105. * t - 37. * t * t)).sin() * 0.18;
        let sample = ((low - high + pulse) * envelope * 12000.) as i16;
        samples.extend_from_slice(&sample.to_le_bytes());
    }
    samples
}
pub(super) fn removed(cx: &mut App) {
    if std::env::var_os("LUMA_SOUND_EFFECTS").as_deref() == Some(std::ffi::OsStr::new("0")) {
        return;
    }
    cx.background_executor()
        .spawn(async {
            // Optional on minimal installations. PipeWire owns the sink, volume and mute.
            if let Ok(mut child) = Command::new("pw-play")
                .args(["--raw", "--channels=1", "--rate=48000", "--format=s16", "-"])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(mut input) = child.stdin.take() {
                    let _ = input.write_all(&puff());
                }
                let _ = child.wait();
            }
        })
        .detach();
}

#[test]
fn bounded_signal() {
    let data = puff();
    assert_eq!(data.len(), 32_304);
    let peak = data
        .chunks_exact(2)
        .map(|p| i16::from_le_bytes([p[0], p[1]]).unsigned_abs())
        .max()
        .unwrap();
    assert!((1000..12000).contains(&peak));
    assert_eq!(&data[..2], &[0, 0]);
    assert_eq!(&data[data.len() - 2..], &[0, 0]);
}
