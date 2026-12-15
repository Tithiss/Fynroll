use anyhow::{ensure, Result};
use std::sync::atomic::{AtomicU16, Ordering};
use std::{
    collections::VecDeque,
    io::Write,
    process::ChildStdin,
    sync::mpsc::SyncSender,
    thread,
    time::{Duration, Instant},
};
use wasapi::*;
static LEVELS: AtomicU16 = AtomicU16::new(u16::from_le_bytes([100, 100]));
pub fn set_levels(levels: [u8; 2]) {
    LEVELS.store(u16::from_le_bytes(levels), Ordering::Relaxed)
}
pub fn devices(input: bool) -> Vec<(String, String)> {
    let Ok(en) = DeviceEnumerator::new() else {
        return vec![];
    };
    let Ok(list) = en.get_device_collection(if input {
        Direction::Capture
    } else {
        Direction::Render
    }) else {
        return vec![];
    };
    (&list)
        .into_iter()
        .flatten()
        .filter_map(|d| Some((d.get_friendlyname().ok()?, d.get_id().ok()?)))
        .collect()
}
struct Stream {
    _client: AudioClient,
    capture: AudioCaptureClient,
    samples: VecDeque<u8>,
}
impl Stream {
    fn open(id: &str, input: bool, pid: u32) -> Result<Self> {
        let mut client = if id == "app" {
            ensure!(pid != 0, "Select a program first");
            AudioClient::new_application_loopback_client(pid, true)?
        } else {
            let en = DeviceEnumerator::new()?;
            let d = if id == "default" {
                en.get_default_device(if input {
                    Direction::Capture
                } else {
                    Direction::Render
                })?
            } else {
                en.get_device(id)?
            };
            d.get_iaudioclient()?
        };
        let fmt = WaveFormat::new(32, 32, SampleType::Float, 48000, 2, None);
        client.initialize_client(
            &fmt,
            Direction::Capture,
            StreamMode::PollingShared {
                autoconvert: true,
                buffer_duration_hns: 1_000_000,
            },
            None,
        )?;
        let capture = client.get_audiocaptureclient()?;
        client.start_stream()?;
        Ok(Self {
            _client: client,
            capture,
            samples: VecDeque::with_capacity(48000),
        })
    }
    fn mix(&mut self, out: &mut [f32], gain: f32) -> Result<()> {
        while self.capture.get_next_packet_size()?.unwrap_or(0) > 0 {
            self.capture.read_from_device_to_deque(&mut self.samples)?;
        }
        let skip = self.samples.len().saturating_sub(38400);
        self.samples.drain(..skip);
        let n = (self.samples.len() / 4).min(out.len());
        for (v, b) in out
            .iter_mut()
            .zip(self.samples.make_contiguous().chunks_exact(4))
        {
            *v += f32::from_le_bytes(b.try_into().unwrap()) * gain;
        }
        self.samples.drain(..4 * n);
        Ok(())
    }
}
pub fn feed(
    mut pipe: ChildStdin,
    pc: String,
    mic: String,
    pid: u32,
    ready: SyncSender<Result<()>>,
) -> Result<()> {
    initialize_mta().ok()?;
    let mut streams = Vec::new();
    for (id, input) in [(&pc, false), (&mic, true)] {
        if !id.is_empty() {
            streams.push((Stream::open(id, input, pid)?, usize::from(input)));
        }
    }
    let _ = ready.send(Ok(()));
    let mut next = Instant::now();
    let mut data = [0u8; 3840];
    loop {
        next += Duration::from_millis(10);
        let mut mixed = [0f32; 960];
        let levels = LEVELS.load(Ordering::Relaxed).to_le_bytes();
        for (stream, channel) in &mut streams {
            stream.mix(&mut mixed, levels[*channel] as f32 / 100.)?;
        }
        for (s, b) in mixed.iter().zip(data.chunks_exact_mut(4)) {
            b.copy_from_slice(&s.clamp(-1., 1.).to_le_bytes());
        }
        pipe.write_all(&data)?;
        if next.elapsed() > Duration::from_millis(250) {
            next = Instant::now();
        }
        thread::sleep(next.saturating_duration_since(Instant::now()));
    }
}
