pub use crate::platform::LocalSpeech;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex, OnceLock,
};

/// 只枚举已安装的日语语音，合成和播放均不得更改系统默认值。
pub trait TtsProvider {
    fn voices(&self) -> Result<Vec<String>, String>;
    fn read(&self, line: &Line, cancelled: &AtomicBool) -> Result<(), String>;
}

pub struct Line {
    pub text: String,
    pub voice: String,
    pub rate: i8,
}

impl Line {
    pub fn new(text: String, voice: String, rate: i8) -> Result<Self, String> {
        if !(-5..=5).contains(&rate) || text.chars().count() > 1000 {
            return Err("朗读长度或语速超出范围。".into());
        }
        if !text.chars().any(char::is_alphanumeric) {
            return Err("没有可朗读的文字。".into());
        }
        // 题目只传日文正文，不传独立代码区。短比较式与日文混排时读成自然语言。
        let text = text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace(">=", "以上")
            .replace("<=", "以下")
            .replace('>', "より大きい")
            .replace('<', "より小さい");
        Ok(Self { text, voice, rate })
    }
}

#[derive(Clone)]
pub struct Request {
    owner: String,
    token: String,
    cancelled: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct Speech {
    current: Mutex<Option<Request>>,
    output: Mutex<()>,
    voices: OnceLock<Vec<String>>,
}

const UNAVAILABLE: &str = "本地朗读暂不可用，仍可阅读文字。";

impl Speech {
    pub fn voices(&self) -> &[String] {
        self.voices.get_or_init(|| {
            crate::platform::LocalSpeech
                .voices()
                .unwrap_or_else(|error| {
                    eprintln!("本地语音检测失败：{error}");
                    Vec::new()
                })
        })
    }

    pub fn start(&self, owner: &str, token: String) -> Result<Request, String> {
        let mut active = self.current.lock().map_err(|_| UNAVAILABLE)?;
        let request = Request {
            owner: owner.to_owned(),
            token,
            cancelled: Arc::default(),
        };
        if let Some(previous) = active.replace(request.clone()) {
            previous.cancelled.store(true, Ordering::Release);
        }
        Ok(request)
    }

    // 延迟到达的停止操作只影响对应的按钮。关闭窗口则取消该窗口的全部朗读。
    pub fn stop(&self, owner: Option<&str>, token: Option<&str>) {
        if let Ok(mut active) = self.current.lock() {
            if active.as_ref().is_some_and(|r| {
                owner.is_none_or(|window| r.owner == window) && token.is_none_or(|id| r.token == id)
            }) {
                if let Some(previous) = active.take() {
                    previous.cancelled.store(true, Ordering::Release);
                }
            }
        }
    }

    pub fn play(
        &self,
        provider: &impl TtsProvider,
        request: Request,
        line: &Line,
    ) -> Result<(), String> {
        // 串行化物理输出。停止与新请求不需要等候播放器完成。
        let _exclusive = self.output.lock().map_err(|_| UNAVAILABLE)?;
        if request.cancelled.load(Ordering::Acquire) {
            return Ok(());
        }
        let result = provider.read(line, &request.cancelled);
        if let Ok(mut current) = self.current.lock() {
            if current
                .as_ref()
                .is_some_and(|r| Arc::ptr_eq(&r.cancelled, &request.cancelled))
            {
                *current = None;
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[derive(Default)]
    struct Offline(AtomicUsize);
    impl TtsProvider for Offline {
        fn voices(&self) -> Result<Vec<String>, String> {
            Ok(Vec::new())
        }
        fn read(&self, _: &Line, _: &AtomicBool) -> Result<(), String> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Err(UNAVAILABLE.into())
        }
    }

    #[test]
    fn new_requests_supersede_old_ones_even_across_windows() {
        let engine = Speech::default();
        let provider = Offline::default();
        let line = Line::new("境界値".into(), String::new(), 0).unwrap();
        let old = engine.start("panel", "first".into()).unwrap();
        let current = engine.start("dashboard", "next".into()).unwrap();
        engine.stop(Some("panel"), None);
        engine.stop(Some("dashboard"), Some("first"));
        assert!(old.cancelled.load(Ordering::Acquire));
        assert!(!current.cancelled.load(Ordering::Acquire));
        engine.play(&provider, old, &line).unwrap();
        assert_eq!(provider.0.load(Ordering::Relaxed), 0);
        assert!(engine.play(&provider, current, &line).is_err());
        assert_eq!(provider.0.load(Ordering::Relaxed), 1);
        assert!(engine.current.lock().unwrap().is_none());
        let pending = engine.start("panel", "last".into()).unwrap();
        engine.stop(None, None);
        engine.play(&provider, pending, &line).unwrap();
        assert_eq!(provider.0.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn refuses_code_noise_and_out_of_range_rates() {
        for text in [" ", "=> ;;", "{}", &"あ".repeat(1001)] {
            assert!(Line::new(text.into(), String::new(), 0).is_err());
        }
        assert!(Line::new("再現".into(), String::new(), 6).is_err());
        assert_eq!(
            Line::new("比較演算子を > から >= に".into(), String::new(), -2)
                .unwrap()
                .text,
            "比較演算子を より大きい から 以上 に"
        );
    }
}
