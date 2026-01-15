//! LLM 스크립트 생성 모듈

mod prompt;
mod anthropic;

pub use prompt::PromptBuilder;
pub use anthropic::AnthropicClient;

use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};
use anyhow::Result;
use async_trait::async_trait;

use crate::config::{AppConfig, LlmConfig};
use crate::event::{AppEvent, ChatMessage, ScriptSuggestion, StreamerUtterance};

/// LLM 클라이언트 트레이트
#[async_trait]
pub trait LlmClient: Send + Sync {
    /// 스크립트 생성 요청
    async fn generate_script(&self, prompt: &str) -> Result<String>;
}

/// 스크립트 생성 엔진
pub struct ScriptEngine {
    client: Arc<dyn LlmClient>,
    prompt_builder: PromptBuilder,
    event_tx: broadcast::Sender<AppEvent>,
    /// 최근 채팅 기록
    recent_chats: Arc<RwLock<Vec<ChatMessage>>>,
    /// 최근 방송인 발화 기록
    recent_utterances: Arc<RwLock<Vec<StreamerUtterance>>>,
    /// 최대 컨텍스트 채팅 수
    max_context_chats: usize,
    /// 최대 컨텍스트 발화 수
    max_context_utterances: usize,
}

impl ScriptEngine {
    /// 새 스크립트 엔진 생성
    pub fn new(
        config: &AppConfig,
        event_tx: broadcast::Sender<AppEvent>,
    ) -> Result<Self> {
        let client: Arc<dyn LlmClient> = match config.llm.provider.as_str() {
            "anthropic" => Arc::new(AnthropicClient::new(&config.llm)?),
            _ => return Err(anyhow::anyhow!("Unsupported LLM provider: {}", config.llm.provider)),
        };

        let prompt_builder = PromptBuilder::new(config);

        Ok(Self {
            client,
            prompt_builder,
            event_tx,
            recent_chats: Arc::new(RwLock::new(Vec::new())),
            recent_utterances: Arc::new(RwLock::new(Vec::new())),
            max_context_chats: 50,
            max_context_utterances: 20,
        })
    }

    /// 채팅 메시지 추가
    pub async fn add_chat(&self, chat: ChatMessage) {
        let mut chats = self.recent_chats.write().await;
        chats.push(chat);

        // 최대 개수 초과 시 오래된 것 제거
        if chats.len() > self.max_context_chats {
            chats.remove(0);
        }
    }

    /// 방송인 발화 추가
    pub async fn add_utterance(&self, utterance: StreamerUtterance) {
        let mut utterances = self.recent_utterances.write().await;
        utterances.push(utterance);

        if utterances.len() > self.max_context_utterances {
            utterances.remove(0);
        }
    }

    /// 스크립트 생성 요청
    pub async fn generate_script(&self) -> Result<ScriptSuggestion> {
        // 컨텍스트 수집
        let chats = self.recent_chats.read().await.clone();
        let utterances = self.recent_utterances.read().await.clone();

        // 프롬프트 생성
        let prompt = self.prompt_builder.build(&chats, &utterances);

        // LLM 호출
        let response = self.client.generate_script(&prompt).await?;

        // 스크립트 파싱
        let suggestion = self.parse_response(&response, &chats)?;

        // 이벤트 발송
        let _ = self.event_tx.send(AppEvent::ScriptGenerated(suggestion.clone()));

        Ok(suggestion)
    }

    /// 자동 생성 루프 시작
    pub async fn start_auto_generation(self: Arc<Self>, interval_secs: u64, min_chats: usize) {
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(interval_secs));

            loop {
                interval.tick().await;

                // 최소 채팅 수 확인
                let chat_count = self.recent_chats.read().await.len();
                if chat_count < min_chats {
                    continue;
                }

                // 스크립트 생성
                match self.generate_script().await {
                    Ok(suggestion) => {
                        tracing::info!("Generated script: {}", suggestion.script);
                    }
                    Err(e) => {
                        tracing::error!("Script generation failed: {}", e);
                    }
                }
            }
        });
    }

    /// LLM 응답 파싱
    fn parse_response(&self, response: &str, chats: &[ChatMessage]) -> Result<ScriptSuggestion> {
        // XML 태그에서 스크립트 추출
        let script = if let Some(start) = response.find("<script>") {
            if let Some(end) = response.find("</script>") {
                response[start + 8..end].trim().to_string()
            } else {
                response.trim().to_string()
            }
        } else {
            response.trim().to_string()
        };

        // 컨텍스트/이유 추출
        let context = if let Some(start) = response.find("<context>") {
            if let Some(end) = response.find("</context>") {
                response[start + 9..end].trim().to_string()
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        // 우선순위 추출
        let priority = if let Some(start) = response.find("<priority>") {
            if let Some(end) = response.find("</priority>") {
                response[start + 10..end].trim().parse().unwrap_or(5)
            } else {
                5
            }
        } else {
            5
        };

        let mut suggestion = ScriptSuggestion::new(script, context, priority);

        // 관련 채팅 ID 연결 (최근 5개)
        suggestion.related_chat_ids = chats
            .iter()
            .rev()
            .take(5)
            .map(|c| c.id)
            .collect();

        Ok(suggestion)
    }
}
