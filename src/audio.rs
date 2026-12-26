//! Local demo audio only. Spotify audio stays in the user's Connect device.
use sdl2::audio::{AudioCallback, AudioDevice, AudioSpecDesired};
use std::io::Cursor;
use symphonia::core::{
    audio::SampleBuffer, codecs::DecoderOptions, formats::FormatOptions, io::MediaSourceStream,
    meta::MetadataOptions, probe::Hint,
};
const SONGS: [&[u8]; 6] = [
    include_bytes!("../assets/0.mp3"),
    include_bytes!("../assets/1.mp3"),
    include_bytes!("../assets/2.mp3"),
    include_bytes!("../assets/3.mp3"),
    include_bytes!("../assets/4.mp3"),
    include_bytes!("../assets/5.mp3"),
];
pub fn decode(i: usize) -> Vec<f32> {
    let src = MediaSourceStream::new(Box::new(Cursor::new(SONGS[i])), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("mp3");
    let mut format = symphonia::default::get_probe()
        .format(
            &hint,
            src,
            &FormatOptions {
                enable_gapless: true,
                ..Default::default()
            },
            &MetadataOptions::default(),
        )
        .unwrap()
        .format;
    let mut decoder = symphonia::default::get_codecs()
        .make(
            &format.default_track().unwrap().codec_params,
            &DecoderOptions::default(),
        )
        .unwrap();
    let mut samples = Vec::new();
    while let Ok(packet) = format.next_packet() {
        if let Ok(buf) = decoder.decode(&packet) {
            let mut block = SampleBuffer::<f32>::new(buf.capacity() as u64, *buf.spec());
            block.copy_interleaved_ref(buf);
            samples.extend_from_slice(block.samples())
        }
    }
    samples
}
pub struct Mixer {
    samples: Vec<f32>,
    index: usize,
    vol: f32,
}
impl AudioCallback for Mixer {
    type Channel = f32;
    fn callback(&mut self, out: &mut [f32]) {
        for sample in out {
            if let Some(v) = self.samples.get(self.index) {
                *sample = v * self.vol;
                self.index += 1
            } else {
                *sample = 0.
            }
        }
    }
}
pub struct Audio {
    device: AudioDevice<Mixer>,
    song: usize,
}
impl Audio {
    pub fn new(s: &sdl2::Sdl) -> Result<Self, String> {
        let wanted = AudioSpecDesired {
            freq: Some(48000),
            channels: Some(2),
            samples: Some(1024),
        };
        let device = s.audio()?.open_playback(None, &wanted, |_| Mixer {
            samples: Vec::new(),
            index: 0,
            vol: 0.6,
        })?;
        Ok(Self {
            device,
            song: usize::MAX,
        })
    }
    pub fn update(&mut self, song: usize, pos: u64, vol: u64, playing: bool) {
        self.device.pause();
        let new = if song != self.song {
            Some(decode(song))
        } else {
            None
        };
        {
            let mut m = self.device.lock();
            if let Some(s) = new {
                m.samples = s;
                self.song = song
            }
            m.index = (pos as usize * 96).min(m.samples.len());
            m.vol = vol as f32 / 100.;
        }
        if playing {
            self.device.resume()
        }
    }
    pub fn position(&mut self) -> (u64, bool) {
        let m = self.device.lock();
        ((m.index / 96) as u64, m.index >= m.samples.len())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audio_is_playable() {
        for (i, ms) in [37500i64, 23000, 25000, 27000, 20000, 19000]
            .iter()
            .enumerate()
        {
            let s = decode(i);
            assert!(s.iter().any(|v| v.abs() > 0.05));
            assert!((s.len() as i64 / 96 - ms).abs() < 100)
        }
    }
}
