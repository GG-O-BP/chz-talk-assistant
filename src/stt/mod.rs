//! 음성 인식(STT) 모듈
//! Whisper를 사용하여 방송인의 마이크 입력을 텍스트로 변환합니다.

mod audio_capture;
mod whisper_engine;

pub use audio_capture::AudioCapture;
pub use whisper_engine::WhisperEngine;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::broadcast;
use anyhow::Result;
use tracing::{info, error};

use crate::config::SttConfig;
use crate::event::{AppEvent, SttState, StreamerUtterance};

/// STT 매니저: 오디오 캡처와 Whisper 엔진을 조율합니다.
pub struct SttManager {
    config: SttConfig,
    event_tx: broadcast::Sender<AppEvent>,
    running: Arc<AtomicBool>,
}

impl SttManager {
    pub fn new(config: SttConfig, event_tx: broadcast::Sender<AppEvent>) -> Self {
        Self {
            config,
            event_tx,
            running: Arc::new(AtomicBool::new(false)),
        }
    }

    /// 현재 STT 상태 가져오기
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    /// STT 시작
    pub async fn start(&mut self) -> Result<()> {
        if self.running.load(Ordering::Relaxed) {
            return Ok(());
        }

        info!("Starting STT with model: {:?}", self.config.model_path);

        // Whisper 엔진 초기화
        let whisper = WhisperEngine::new(&self.config)?;

        // 오디오 캡처 초기화
        let audio_capture = AudioCapture::new(self.config.input_device.clone())?;

        let running = Arc::clone(&self.running);
        running.store(true, Ordering::Relaxed);

        let event_tx = self.event_tx.clone();
        let language = self.config.language.clone();

        // STT 태스크 시작
        std::thread::spawn(move || {
            // 상태 업데이트
            let _ = event_tx.send(AppEvent::SttStateChanged(SttState::Listening));

            // 오디오 버퍼 (3초 분량씩 처리)
            let sample_rate = 16000;
            let buffer_duration_secs = 3;
            let buffer_size = sample_rate * buffer_duration_secs;
            let mut audio_buffer: Vec<f32> = Vec::with_capacity(buffer_size);

            let audio_rx = audio_capture.start();

            while running.load(Ordering::Relaxed) {
                // 오디오 데이터 수신
                match audio_rx.try_recv() {
                    Ok(samples) => {
                        // 빈 샘플 무시 (heartbeat)
                        if samples.is_empty() {
                            continue;
                        }

                        audio_buffer.extend(samples);

                        // 버퍼가 충분히 차면 처리
                        if audio_buffer.len() >= buffer_size {
                            let _ = event_tx.send(AppEvent::SttStateChanged(SttState::Processing));

                            // Whisper로 텍스트 변환
                            match whisper.transcribe(&audio_buffer, &language) {
                                Ok(text) => {
                                    if !text.trim().is_empty() {
                                        let utterance = StreamerUtterance::new(
                                            text.trim().to_string(),
                                            0.9, // 신뢰도
                                        );
                                        let _ = event_tx.send(AppEvent::UtteranceRecognized(utterance));
                                    }
                                }
                                Err(e) => {
                                    error!("Whisper error: {}", e);
                                }
                            }

                            // 버퍼 클리어 (오버랩 유지)
                            let overlap = buffer_size / 4;
                            if audio_buffer.len() > overlap {
                                audio_buffer = audio_buffer.split_off(audio_buffer.len() - overlap);
                            } else {
                                audio_buffer.clear();
                            }

                            let _ = event_tx.send(AppEvent::SttStateChanged(SttState::Listening));
                        }
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        // 데이터 없음, 잠시 대기
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        error!("Audio capture disconnected");
                        break;
                    }
                }
            }

            let _ = event_tx.send(AppEvent::SttStateChanged(SttState::Idle));
            info!("STT task ended");
        });

        Ok(())
    }

    /// STT 중지
    pub async fn stop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}
