use crate::speech::{Line, TtsProvider};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use windows::{
    core::HSTRING,
    Foundation::TypedEventHandler,
    Media::{
        Core::MediaSource,
        Playback::MediaPlayer,
        SpeechSynthesis::{SpeechSynthesisStream, SpeechSynthesizer, VoiceInformation},
    },
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};

pub struct LocalSpeech;
const NO_VOICE: &str = "本机暂未安装日语语音。可在 Windows 设置的「时间和语言 → 语音」中添加。";
const FAILURE: &str = "Windows 本地朗读不可用，请检查日语语音与音频输出设备。";

// 合成与播放在工作线程执行。界面线程已经由 WebView2 初始化为单线程单元。
struct Apartment;
impl Apartment {
    fn enter() -> Result<Self, String> {
        // SAFETY: 每个成功的初始化均在此线程上由 Drop 配对释放。
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|_| FAILURE)?;
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: 此线程成功进入运行时，局部媒体对象已先行释放。
        unsafe { RoUninitialize() }
    }
}

fn japanese() -> windows::core::Result<Vec<(String, VoiceInformation)>> {
    let installed = SpeechSynthesizer::AllVoices()?;
    let mut voices = Vec::new();
    for i in 0..installed.Size()? {
        let voice = installed.GetAt(i)?;
        if voice.Language()?.to_string().split('-').next() == Some("ja") {
            voices.push((voice.DisplayName()?.to_string(), voice));
        }
    }
    Ok(voices)
}

fn synthesize(
    line: &Line,
    cancelled: &AtomicBool,
) -> Result<Option<SpeechSynthesisStream>, String> {
    let (_, voice) = japanese()
        .map_err(|_| FAILURE)?
        .into_iter()
        .find(|(name, _)| line.voice.is_empty() || line.voice == *name)
        .ok_or(NO_VOICE)?;
    let synth = SpeechSynthesizer::new().map_err(|_| FAILURE)?;
    synth.SetVoice(&voice).map_err(|_| FAILURE)?;
    synth
        .Options()
        .and_then(|options| options.SetSpeakingRate(1.0 + 0.08 * f64::from(line.rate)))
        .map_err(|_| FAILURE)?;
    let job = synth
        .SynthesizeTextToStreamAsync(&HSTRING::from(&line.text))
        .map_err(|_| FAILURE)?;
    let (send, recv) = mpsc::channel();
    job.when(move |result| {
        let _ = send.send(result);
    })
    .map_err(|_| FAILURE)?;
    let start = Instant::now();
    loop {
        if cancelled.load(Ordering::Acquire) {
            let _ = job.Cancel();
            return Ok(None);
        }
        match recv.recv_timeout(Duration::from_millis(30)) {
            Ok(stream) => return stream.map(Some).map_err(|_| FAILURE.into()),
            Err(mpsc::RecvTimeoutError::Timeout) if start.elapsed().as_secs() < 12 => continue,
            Err(_) => {
                let _ = job.Cancel();
                return Err("语音合成超时，请重试。".into());
            }
        }
    }
}

fn play(
    player: &MediaPlayer,
    stream: &SpeechSynthesisStream,
    cancelled: &AtomicBool,
) -> windows::core::Result<bool> {
    // 关闭系统媒体按键接管，媒体源只使用本次请求的本地合成流。
    player.CommandManager()?.SetIsEnabled(false)?;
    player.SetAutoPlay(false)?;
    let (send, recv) = mpsc::channel();
    let ended = send.clone();
    player.MediaEnded(&TypedEventHandler::new(move |_, _| {
        let _ = ended.send(true);
        Ok(())
    }))?;
    player.MediaFailed(&TypedEventHandler::new(move |_, _| {
        let _ = send.send(false);
        Ok(())
    }))?;
    let source = MediaSource::CreateFromStream(stream, &stream.ContentType()?)?;
    player.SetSource(&source)?;
    if cancelled.load(Ordering::Acquire) {
        return Ok(true);
    }
    player.Play()?;
    let start = Instant::now();
    while !cancelled.load(Ordering::Acquire) {
        match recv.recv_timeout(Duration::from_millis(30)) {
            Ok(success) => return Ok(success),
            Err(mpsc::RecvTimeoutError::Timeout) if start.elapsed().as_secs() < 120 => continue,
            Err(_) => return Ok(false),
        }
    }
    Ok(true)
}

impl TtsProvider for LocalSpeech {
    fn voices(&self) -> Result<Vec<String>, String> {
        japanese()
            .map(|voices| voices.into_iter().map(|v| v.0).collect())
            .map_err(|_| FAILURE.into())
    }

    fn read(&self, line: &Line, cancelled: &AtomicBool) -> Result<(), String> {
        let _runtime = Apartment::enter()?;
        let Some(stream) = synthesize(line, cancelled)? else {
            return Ok(());
        };
        let player = MediaPlayer::new().map_err(|_| FAILURE)?;
        let result = play(&player, &stream, cancelled);
        let _ = player.Pause();
        let _ = player.Close();
        let _ = stream.Close();
        if matches!(result, Ok(true)) {
            Ok(())
        } else {
            Err(FAILURE.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_voice_produces_an_audio_stream_or_explicitly_degrades() {
        let _runtime = Apartment::enter().unwrap();
        let line = Line::new("境界値を確認しましょう。".into(), String::new(), -1).unwrap();
        let voices = LocalSpeech.voices().unwrap_or_default();
        let result = synthesize(&line, &AtomicBool::new(false));
        if voices.is_empty() {
            assert!(matches!(result, Err(e) if e == NO_VOICE || e == FAILURE));
        } else {
            let stream = result.unwrap().unwrap();
            let size = stream.Size().unwrap();
            eprintln!("Windows 日语语音 {} 个，合成流 {size} 字节", voices.len());
            assert!(size > 44);
            assert!(stream
                .ContentType()
                .unwrap()
                .to_string()
                .starts_with("audio/"));
        }
    }
}
