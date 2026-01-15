//! 방송 설정 모듈
//! 타겟층 정보, 방송인 RP, API 키 등을 관리합니다.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use anyhow::Result;

/// 타겟 시청자층 정보
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetAudience {
    /// 주요 성별 (예: "남성", "여성", "전체")
    pub gender: String,
    /// 주요 연령대 (예: "10대", "20대", "20-30대")
    pub age_range: String,
    /// 주요 관심사 목록
    pub interests: Vec<String>,
    /// 컨텐츠 주제
    pub content_topics: Vec<String>,
}

impl Default for TargetAudience {
    fn default() -> Self {
        Self {
            gender: "전체".to_string(),
            age_range: "20-30대".to_string(),
            interests: vec!["게임".to_string(), "엔터테인먼트".to_string()],
            content_topics: vec!["게임 방송".to_string()],
        }
    }
}

/// 방송인 롤플레이(RP) 설정
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamerRP {
    /// 방송인 닉네임/캐릭터명
    pub name: String,
    /// 캐릭터 설정/페르소나
    pub persona: String,
    /// 말투 스타일 (예: "친근한 반말", "존댓말", "츤데레")
    pub speaking_style: String,
    /// 특징적인 표현이나 유행어
    pub catchphrases: Vec<String>,
    /// 피해야 할 주제나 표현
    pub avoid_topics: Vec<String>,
}

impl Default for StreamerRP {
    fn default() -> Self {
        Self {
            name: "스트리머".to_string(),
            persona: "시청자들과 소통하는 것을 좋아하는 게이머".to_string(),
            speaking_style: "친근한 반말".to_string(),
            catchphrases: vec![],
            avoid_topics: vec!["정치".to_string(), "종교".to_string()],
        }
    }
}

/// 치지직 연동 설정
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChzzkConfig {
    /// 채널 ID
    pub channel_id: String,
    /// NID_AUT 쿠키 (선택적, 로그인 필요 기능용)
    pub nid_aut: Option<String>,
    /// NID_SES 쿠키 (선택적, 로그인 필요 기능용)
    pub nid_ses: Option<String>,
}

impl Default for ChzzkConfig {
    fn default() -> Self {
        Self {
            channel_id: String::new(),
            nid_aut: None,
            nid_ses: None,
        }
    }
}

/// LLM API 설정
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    /// API 제공자 (anthropic, openai 등)
    pub provider: String,
    /// API 키
    pub api_key: String,
    /// 사용할 모델
    pub model: String,
    /// 최대 토큰 수
    pub max_tokens: u32,
    /// Temperature 설정
    pub temperature: f32,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            provider: "anthropic".to_string(),
            api_key: String::new(),
            model: "claude-sonnet-4-20250514".to_string(),
            max_tokens: 1024,
            temperature: 0.7,
        }
    }
}

/// 음성 인식 설정
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SttConfig {
    /// Whisper 모델 경로
    pub model_path: PathBuf,
    /// 언어 설정
    pub language: String,
    /// 오디오 입력 장치 이름 (None이면 기본 장치)
    pub input_device: Option<String>,
}

impl Default for SttConfig {
    fn default() -> Self {
        Self {
            model_path: PathBuf::from("models/ggml-medium.bin"),
            language: "ko".to_string(),
            input_device: None,
        }
    }
}

/// 전체 애플리케이션 설정
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub target_audience: TargetAudience,
    pub streamer_rp: StreamerRP,
    pub chzzk: ChzzkConfig,
    pub llm: LlmConfig,
    pub stt: SttConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            target_audience: TargetAudience::default(),
            streamer_rp: StreamerRP::default(),
            chzzk: ChzzkConfig::default(),
            llm: LlmConfig::default(),
            stt: SttConfig::default(),
        }
    }
}

impl AppConfig {
    /// 설정 파일에서 로드
    pub fn load(path: &PathBuf) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let config: AppConfig = toml::from_str(&content)?;
        Ok(config)
    }

    /// 설정 파일로 저장
    pub fn save(&self, path: &PathBuf) -> Result<()> {
        let content = toml::to_string_pretty(self)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, content)?;
        Ok(())
    }

    /// 기본 설정 파일 경로
    pub fn default_path() -> PathBuf {
        directories::ProjectDirs::from("com", "chz-talk", "assistant")
            .map(|dirs| dirs.config_dir().join("config.toml"))
            .unwrap_or_else(|| PathBuf::from("config.toml"))
    }

    /// XML 형식으로 프롬프트용 컨텍스트 생성
    pub fn to_prompt_context(&self) -> String {
        format!(
            r#"<broadcast-context>
  <target-audience>
    <gender>{}</gender>
    <age-range>{}</age-range>
    <interests>{}</interests>
    <content-topics>{}</content-topics>
  </target-audience>
  <streamer-persona>
    <name>{}</name>
    <persona>{}</persona>
    <speaking-style>{}</speaking-style>
    <catchphrases>{}</catchphrases>
    <avoid-topics>{}</avoid-topics>
  </streamer-persona>
</broadcast-context>"#,
            self.target_audience.gender,
            self.target_audience.age_range,
            self.target_audience.interests.join(", "),
            self.target_audience.content_topics.join(", "),
            self.streamer_rp.name,
            self.streamer_rp.persona,
            self.streamer_rp.speaking_style,
            self.streamer_rp.catchphrases.join(", "),
            self.streamer_rp.avoid_topics.join(", "),
        )
    }
}
