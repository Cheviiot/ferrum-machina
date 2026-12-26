//! Ролики (`m3d::mVideoPlayer`): WMV через Windows Media Foundation вместо DirectShow оригинала. Кадры — RGB32 от
//! видеопроцессора MF (переводятся в RGBA), звук — float PCM в поток микшера. Время ролика идёт по настоящему
//! времени кадра; кадр показывается, когда его метка подошла.

#[cfg(windows)]
mod mf {
use anyhow::{anyhow, Result};
use std::collections::VecDeque;
use std::path::Path;
use windows::core::HSTRING;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
const AUDIO: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;

pub struct Video {
    reader: IMFSourceReader,
    pub width: u32,
    pub height: u32,
    /// Шаг строки RGB32 (`MF_MT_DEFAULT_STRIDE`): меньше нуля — строки снизу вверх.
    stride: i32,
    /// Частота и каналы звука, если он есть.
    pub audio: Option<(u32, u16)>,
    /// Время ролика, с; следующий кадр (метка, RGBA) и последний показанный.
    clock: f64,
    next: Option<(f64, Vec<u8>)>,
    pub frame: Option<Vec<u8>>,
    video_done: bool,
    audio_done: bool,
    /// Звук, ещё не отданный микшеру.
    pub samples: VecDeque<f32>,
}

impl Video {
    pub fn open(path: &Path) -> Result<Video> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
            let mut attrs: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attrs, 1)?;
            let attrs = attrs.ok_or_else(|| anyhow!("MFCreateAttributes"))?;
            // Видеопроцессор MF переводит кадры в RGB32.
            attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
            let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), &attrs)?;
            let video = MFCreateMediaType()?;
            video.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            video.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
            reader.SetCurrentMediaType(VIDEO, None, &video)?;
            let cur = reader.GetCurrentMediaType(VIDEO)?;
            let size = cur.GetUINT64(&MF_MT_FRAME_SIZE)?;
            let (width, height) = ((size >> 32) as u32, size as u32);
            let stride = cur.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|s| s as i32).unwrap_or(width as i32 * 4);
            let audio = (|| -> windows::core::Result<(u32, u16)> {
                let a = MFCreateMediaType()?;
                a.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                a.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)?;
                reader.SetCurrentMediaType(AUDIO, None, &a)?;
                let cur = reader.GetCurrentMediaType(AUDIO)?;
                Ok((cur.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?, cur.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)? as u16))
            })()
            .ok();
            if audio.is_none() {
                let _ = reader.SetStreamSelection(AUDIO, false);
            }
            Ok(Video { reader, width, height, stride, audio_done: audio.is_none(), audio, clock: 0.0, next: None, frame: None, video_done: false, samples: VecDeque::new() })
        }
    }

    /// Следующий образец потока: метка, с, и байты; конец потока — `None`.
    fn read(&mut self, stream: u32) -> Option<(f64, Vec<u8>)> {
        unsafe {
            loop {
                let mut flags = 0u32;
                let mut ts = 0i64;
                let mut sample: Option<IMFSample> = None;
                if self.reader.ReadSample(stream, 0, None, Some(&mut flags), Some(&mut ts), Some(&mut sample)).is_err() {
                    return None;
                }
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    return None;
                }
                let Some(sample) = sample else { continue };
                let buf = sample.ConvertToContiguousBuffer().ok()?;
                let mut ptr = std::ptr::null_mut();
                let mut len = 0u32;
                buf.Lock(&mut ptr, None, Some(&mut len)).ok()?;
                let bytes = std::slice::from_raw_parts(ptr, len as usize).to_vec();
                let _ = buf.Unlock();
                return Some((ts as f64 / 1e7, bytes));
            }
        }
    }

    /// RGB32 (BGRX) кадра → RGBA сверху вниз.
    fn rgba(&self, bgrx: &[u8]) -> Vec<u8> {
        let (w, h) = (self.width as usize, self.height as usize);
        let pitch = self.stride.unsigned_abs() as usize;
        let mut out = vec![255u8; w * h * 4];
        for y in 0..h {
            let src_row = if self.stride < 0 { h - 1 - y } else { y };
            let Some(row) = bgrx.get(src_row * pitch..src_row * pitch + w * 4) else { break };
            for x in 0..w {
                let (s, d) = (&row[x * 4..x * 4 + 4], &mut out[(y * w + x) * 4..(y * w + x) * 4 + 4]);
                d[0] = s[2];
                d[1] = s[1];
                d[2] = s[0];
            }
        }
        out
    }

    /// Ход ролика на `dt` с: звук — вперёд на полсекунды, кадр — последний, чья метка подошла. `false` — ролик кончился.
    pub fn advance(&mut self, dt: f32) -> bool {
        self.clock += dt as f64;
        if let Some((rate, ch)) = self.audio {
            let ahead = (rate as f64 * ch as f64 * 0.5) as usize;
            while !self.audio_done && self.samples.len() < ahead {
                match self.read(AUDIO) {
                    Some((_, b)) => self.samples.extend(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))),
                    None => self.audio_done = true,
                }
            }
        }
        loop {
            if self.next.is_none() && !self.video_done {
                match self.read(VIDEO) {
                    Some((t, b)) => self.next = Some((t, self.rgba(&b))),
                    None => self.video_done = true,
                }
            }
            match self.next.take() {
                Some((t, f)) if t <= self.clock => self.frame = Some(f),
                other => {
                    self.next = other;
                    break;
                }
            }
        }
        !(self.video_done && self.next.is_none() && self.audio_done && self.samples.is_empty())
    }

    pub fn audio_done(&self) -> bool {
        self.audio_done
    }
}

}

#[cfg(windows)]
pub use mf::Video;

#[cfg(not(windows))]
mod ffmpeg {
    use anyhow::{bail, Context, Result};
    use std::collections::VecDeque;
    use std::io::Read;
    use std::path::Path;
    use std::process::{Child, ChildStdout, Command, Stdio};

    /// Звук ролика всегда приводится к этому формату: микшер принимает поток с любыми частотой и каналами.
    const RATE: u32 = 48_000;
    const CHANNELS: u16 = 2;

    fn program() -> String {
        std::env::var("EXM_FFMPEG").unwrap_or_else(|_| "ffmpeg".into())
    }

    struct Meta {
        width: u32,
        height: u32,
        fps: f64,
        audio: bool,
    }

    /// Параметры потоков из справки `ffmpeg -i`: размер кадра, частота кадров, есть ли звук.
    /// `ffprobe` не нужен — на части систем он ставится отдельным пакетом.
    fn probe(path: &Path) -> Result<Meta> {
        let out = Command::new(program())
            .args(["-hide_banner", "-nostdin", "-i"])
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .with_context(|| format!("запуск {} (для роликов WMV на Linux нужен ffmpeg)", program()))?;
        let text = String::from_utf8_lossy(&out.stderr);
        let mut meta = Meta { width: 0, height: 0, fps: 25.0, audio: false };
        let mut video_seen = false;
        for line in text.lines() {
            let line = line.trim_start();
            if !line.starts_with("Stream #") {
                continue;
            }
            if let Some(i) = line.find(": Video:") {
                if video_seen {
                    continue;
                }
                let detail = &line[i + ": Video:".len()..];
                for field in detail.split(',').flat_map(str::split_whitespace) {
                    let Some((w, h)) = field.split_once('x') else { continue };
                    if let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>()) {
                        if w > 0 && h > 0 {
                            meta.width = w;
                            meta.height = h;
                            break;
                        }
                    }
                }
                for field in detail.split(',').map(str::trim) {
                    if let Some(v) = field.strip_suffix(" fps") {
                        if let Ok(fps) = v.trim().parse::<f64>() {
                            if fps > 0.0 {
                                meta.fps = fps;
                            }
                        }
                    }
                }
                video_seen = meta.width > 0;
            } else if line.contains(": Audio:") {
                meta.audio = true;
            }
        }
        if meta.width == 0 || meta.height == 0 {
            bail!("ffmpeg не нашёл видеопоток в {}", path.display());
        }
        Ok(meta)
    }

    struct Stream {
        child: Child,
        out: ChildStdout,
    }

    impl Stream {
        fn spawn(args: &[&str], path: &Path) -> Result<Stream> {
            let mut child = Command::new(program())
                .args(["-v", "error", "-nostdin", "-i"])
                .arg(path)
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .with_context(|| format!("запуск {}", program()))?;
            let out = child.stdout.take().context("ffmpeg: нет stdout")?;
            Ok(Stream { child, out })
        }
    }

    impl Drop for Stream {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    pub struct Video {
        pub width: u32,
        pub height: u32,
        /// Частота и каналы звука, если он есть.
        pub audio: Option<(u32, u16)>,
        /// Время ролика, с; следующий кадр (метка, RGBA) и последний показанный.
        clock: f64,
        next: Option<(f64, Vec<u8>)>,
        pub frame: Option<Vec<u8>>,
        video_done: bool,
        audio_done: bool,
        /// Звук, ещё не отданный микшеру.
        pub samples: VecDeque<f32>,
        fps: f64,
        frame_index: u64,
        video: Option<Stream>,
        audio_stream: Option<Stream>,
        audio_pending: Vec<u8>,
    }

    impl Video {
        pub fn open(path: &Path) -> Result<Video> {
            let meta = probe(path)?;
            // Кадры — RGBA сверху вниз, как их ждёт `Renderer::video_frame`.
            let video = Stream::spawn(&["-map", "0:v:0", "-an", "-f", "rawvideo", "-pix_fmt", "rgba", "-"], path)?;
            let audio_stream = if meta.audio {
                Some(Stream::spawn(&["-map", "0:a:0", "-vn", "-f", "f32le", "-ac", "2", "-ar", "48000", "-"], path)?)
            } else {
                None
            };
            Ok(Video {
                width: meta.width, height: meta.height, audio: audio_stream.as_ref().map(|_| (RATE, CHANNELS)),
                clock: 0.0, next: None, frame: None, video_done: false, audio_done: audio_stream.is_none(),
                samples: VecDeque::new(), fps: meta.fps, frame_index: 0, video: Some(video), audio_stream, audio_pending: Vec::new(),
            })
        }

        /// Следующий кадр RGBA; конец потока — `None`.
        fn read_frame(&mut self) -> Option<Vec<u8>> {
            let stream = self.video.as_mut()?;
            let mut bytes = vec![0u8; self.width as usize * self.height as usize * 4];
            match stream.out.read_exact(&mut bytes) {
                Ok(()) => Some(bytes),
                Err(_) => {
                    self.video = None;
                    None
                }
            }
        }

        fn pump_audio(&mut self) {
            let ahead = (RATE as usize * CHANNELS as usize) / 2;
            while !self.audio_done && self.samples.len() < ahead {
                let Some(stream) = self.audio_stream.as_mut() else {
                    self.audio_done = true;
                    break;
                };
                let mut buf = [0u8; 4096];
                match stream.out.read(&mut buf) {
                    Ok(0) | Err(_) => {
                        self.audio_done = true;
                        self.audio_stream = None;
                    }
                    Ok(n) => {
                        self.audio_pending.extend_from_slice(&buf[..n]);
                        let whole = self.audio_pending.len() / 4 * 4;
                        if whole > 0 {
                            self.samples.extend(self.audio_pending[..whole].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])));
                            self.audio_pending.drain(..whole);
                        }
                    }
                }
            }
        }

        /// Ход ролика на `dt` с: звук — вперёд на полсекунды, кадр — последний, чья метка подошла. `false` — ролик кончился.
        pub fn advance(&mut self, dt: f32) -> bool {
            self.clock += dt as f64;
            self.pump_audio();
            loop {
                if self.next.is_none() && !self.video_done {
                    match self.read_frame() {
                        Some(bytes) => {
                            self.next = Some((self.frame_index as f64 / self.fps, bytes));
                            self.frame_index += 1;
                        }
                        None => self.video_done = true,
                    }
                }
                match self.next.take() {
                    Some((t, f)) if t <= self.clock => self.frame = Some(f),
                    other => {
                        self.next = other;
                        break;
                    }
                }
            }
            !(self.video_done && self.next.is_none() && self.audio_done && self.samples.is_empty())
        }

        pub fn audio_done(&self) -> bool {
            self.audio_done
        }
    }
}

#[cfg(not(windows))]
pub use ffmpeg::Video;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;

    /// Логотип Таргема открывается, у него есть размер, кадры и звук.
    #[test]
    #[ignore = "фиксированный снимок ComRem, см. CLAUDE.md"]
    fn logo_decodes() {
        let game = Game::open(crate::test_snapshot()).expect("игра");
        let mut v = Video::open(&game.resolve("data\\video\\logotargem.wmv")).expect("ролик");
        assert!(v.width > 0 && v.height > 0);
        assert!(v.advance(0.5));
        let f = v.frame.as_ref().expect("кадр");
        assert_eq!(f.len(), (v.width * v.height * 4) as usize);
        if v.audio.is_some() {
            assert!(!v.samples.is_empty());
        }
    }

    /// `EXM_VIDEO_DUMP=файл.png`: кадр вступления на 30-й секунде — проверка цветов и порядка строк глазами.
    #[test]
    #[ignore = "фиксированный снимок ComRem, см. CLAUDE.md"]
    fn intro_frame_dump() {
        let game = Game::open(crate::test_snapshot()).expect("игра");
        let mut v = Video::open(&game.resolve("data/video/intro_rus_field.wmv")).expect("ролик");
        for _ in 0..300 {
            v.advance(0.1);
            v.samples.clear();
        }
        let f = v.frame.clone().expect("кадр");
        assert_eq!(f.len(), v.width as usize * v.height as usize * 4);
        if let Ok(out) = std::env::var("EXM_VIDEO_DUMP") {
            image::save_buffer(&out, &f, v.width, v.height, image::ExtendedColorType::Rgba8).expect("png");
        }
        println!("{}x{}, звук {:?}", v.width, v.height, v.audio);
    }

    /// На Linux/Unix ролик декодируется через `ffmpeg`: кадры RGBA и звук float PCM.
    #[cfg(not(windows))]
    #[test]
    fn ffmpeg_decodes_wmv() {
        use std::process::Command;
        let dir = std::env::temp_dir().join(format!("exm-video-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("clip.wmv");
        let status = Command::new(std::env::var("EXM_FFMPEG").unwrap_or_else(|_| "ffmpeg".into()))
            .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc=size=64x48:rate=25",
                "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=44100", "-t", "1", "-c:v", "wmv2", "-c:a", "wmav2"])
            .arg(&path).status();
        let Ok(status) = status else { eprintln!("ffmpeg не установлен — проверка ролика пропущена"); return; };
        assert!(status.success(), "ffmpeg не собрал тестовый ролик");
        let mut v = Video::open(&path).expect("ролик");
        assert_eq!((v.width, v.height), (64, 48));
        assert!(v.audio.is_some());
        assert!(v.advance(0.5));
        assert_eq!(v.frame.as_ref().map(|f| f.len()), Some(64 * 48 * 4));
        assert!(!v.samples.is_empty(), "звук ролика должен прийти в микшер");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
