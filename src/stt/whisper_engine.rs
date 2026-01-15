//! Whisper 음성 인식 엔진

use anyhow::{anyhow, Result};
use std::path::Path;
use tracing::info;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::config::SttConfig;

/// Whisper 엔진
pub struct WhisperEngine {
    ctx: WhisperContext,
}

impl WhisperEngine {
    /// 새 Whisper 엔진 생성
    pub fn new(config: &SttConfig) -> Result<Self> {
        let model_path = &config.model_path;

        if !model_path.exists() {
            return Err(anyhow!(
                "Whisper model not found at {:?}. Please download from: \
                https://huggingface.co/ggerganov/whisper.cpp/tree/main",
                model_path
            ));
        }

        info!("Loading Whisper model from {:?}", model_path);

        let ctx = WhisperContext::new_with_params(
            model_path.to_str().unwrap(),
            WhisperContextParameters::default(),
        )
        .map_err(|e| anyhow!("Failed to load Whisper model: {}", e))?;

        info!("Whisper model loaded successfully");

        Ok(Self { ctx })
    }

    /// 오디오 데이터를 텍스트로 변환
    pub fn transcribe(&self, audio: &[f32], language: &str) -> Result<String> {
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });

        // 언어 설정
        params.set_language(Some(language));

        // 자동 언어 감지 비활성화 (한국어 고정)
        params.set_translate(false);

        // 출력 설정
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);

        // 성능 최적화
        params.set_n_threads(4);
        params.set_single_segment(true);

        // 상태 생성 및 추론 실행
        let mut state = self.ctx.create_state()
            .map_err(|e| anyhow!("Failed to create Whisper state: {}", e))?;

        state.full(params, audio)
            .map_err(|e| anyhow!("Whisper inference failed: {}", e))?;

        // 결과 수집 - full_n_segments()는 c_int를 직접 반환
        let num_segments = state.full_n_segments();

        let mut result = String::new();

        for i in 0..num_segments {
            // get_segment은 Option<WhisperSegment>를 반환
            if let Some(segment) = state.get_segment(i) {
                result.push_str(&segment.to_string());
                result.push(' ');
            }
        }

        Ok(result.trim().to_string())
    }
}

/// Whisper 모델 다운로드 URL 정보
pub fn get_model_urls() -> Vec<(&'static str, &'static str)> {
    vec![
        ("tiny", "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin"),
        ("base", "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin"),
        ("small", "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin"),
        ("medium", "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.bin"),
        ("large", "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3.bin"),
    ]
}

/// 모델 파일 다운로드
pub async fn download_model(model_name: &str, dest_path: &Path) -> Result<()> {
    let urls = get_model_urls();
    let (_, url) = urls
        .iter()
        .find(|(name, _)| *name == model_name)
        .ok_or_else(|| anyhow!("Unknown model: {}", model_name))?;

    info!("Downloading {} model from {}", model_name, url);

    let client = reqwest::Client::new();
    let response = client.get(*url).send().await?;

    if !response.status().is_success() {
        return Err(anyhow!("Download failed: {}", response.status()));
    }

    // 디렉토리 생성
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // 파일 저장
    let bytes = response.bytes().await?;
    std::fs::write(dest_path, bytes)?;

    info!("Model downloaded to {:?}", dest_path);

    Ok(())
}
