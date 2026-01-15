//! 오디오 캡처 모듈
//! cpal을 사용하여 마이크로부터 오디오를 캡처합니다.

use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::mpsc::{self, Receiver, Sender};
use tracing::{debug, error, info};

const TARGET_SAMPLE_RATE: u32 = 16000;

/// 오디오 캡처 핸들러
pub struct AudioCapture {
    device_name: Option<String>,
}

impl AudioCapture {
    pub fn new(device_name: Option<String>) -> Result<Self> {
        Ok(Self { device_name })
    }

    /// 사용 가능한 입력 장치 목록 가져오기
    pub fn list_devices() -> Result<Vec<String>> {
        let host = cpal::default_host();
        let devices: Vec<String> = host
            .input_devices()?
            .filter_map(|d| d.description().ok().map(|desc| desc.name().to_string()))
            .collect();
        Ok(devices)
    }

    /// 오디오 캡처 시작, 샘플 데이터를 받을 채널 반환
    pub fn start(&self) -> Receiver<Vec<f32>> {
        let (tx, rx): (Sender<Vec<f32>>, Receiver<Vec<f32>>) = mpsc::channel();

        let device_name = self.device_name.clone();

        std::thread::spawn(move || {
            if let Err(e) = Self::capture_loop(device_name, tx) {
                error!("Audio capture error: {}", e);
            }
        });

        rx
    }

    fn capture_loop(device_name: Option<String>, tx: Sender<Vec<f32>>) -> Result<()> {
        let host = cpal::default_host();

        // 입력 장치 선택
        let device = if let Some(name) = device_name {
            host.input_devices()?
                .find(|d| d.description().map(|desc| desc.name() == name).unwrap_or(false))
                .ok_or_else(|| anyhow!("Device not found: {}", name))?
        } else {
            host.default_input_device()
                .ok_or_else(|| anyhow!("No default input device"))?
        };

        let device_desc = device
            .description()
            .map(|d| d.name().to_string())
            .unwrap_or_else(|_| "Unknown".to_string());
        info!("Using input device: {}", device_desc);

        // 지원되는 설정 확인
        let config = device.default_input_config()?;
        let sample_rate = config.sample_rate();
        let channels = config.channels() as usize;

        info!("Audio config: {} Hz, {} channels", sample_rate, channels);

        let tx_clone = tx.clone();

        // 버퍼
        let buffer_size = 1024;
        let mut mono_buffer: Vec<f32> = Vec::with_capacity(buffer_size * 2);

        // 리샘플 비율 계산 (단순 선형 보간 사용)
        let resample_ratio = TARGET_SAMPLE_RATE as f32 / sample_rate as f32;
        let needs_resample = (resample_ratio - 1.0).abs() > 0.01;

        let err_fn = |err| {
            error!("Audio stream error: {}", err);
        };

        let stream = device.build_input_stream(
            &config.into(),
            move |data: &[f32], _: &cpal::InputCallbackInfo| {
                // 스테레오 → 모노 변환
                for chunk in data.chunks(channels) {
                    let mono_sample: f32 = chunk.iter().sum::<f32>() / channels as f32;
                    mono_buffer.push(mono_sample);
                }

                // 버퍼가 충분히 차면 전송
                if mono_buffer.len() >= buffer_size {
                    let samples = if needs_resample {
                        // 간단한 선형 보간 리샘플링
                        simple_resample(&mono_buffer, resample_ratio)
                    } else {
                        mono_buffer.clone()
                    };

                    if !samples.is_empty() {
                        if tx_clone.send(samples).is_err() {
                            debug!("Receiver dropped");
                        }
                    }

                    mono_buffer.clear();
                }
            },
            err_fn,
            None,
        )?;

        stream.play()?;
        info!("Audio capture started");

        // 스트림 유지 (채널이 끊기면 종료)
        loop {
            std::thread::sleep(std::time::Duration::from_millis(100));
            // tx가 드롭되면 종료
            if tx.send(vec![]).is_err() {
                break;
            }
        }

        Ok(())
    }
}

/// 간단한 선형 보간 리샘플링
fn simple_resample(input: &[f32], ratio: f32) -> Vec<f32> {
    let output_len = (input.len() as f32 * ratio) as usize;
    let mut output = Vec::with_capacity(output_len);

    for i in 0..output_len {
        let src_idx = i as f32 / ratio;
        let idx0 = src_idx.floor() as usize;
        let idx1 = (idx0 + 1).min(input.len() - 1);
        let frac = src_idx - idx0 as f32;

        let sample = input[idx0] * (1.0 - frac) + input[idx1] * frac;
        output.push(sample);
    }

    output
}
