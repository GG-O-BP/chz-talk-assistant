//! 프롬프트 빌더
//! XML 태그를 활용한 구조화된 프롬프트를 생성합니다.

use crate::config::AppConfig;
use crate::event::{ChatMessage, StreamerUtterance};

/// 프롬프트 빌더
pub struct PromptBuilder {
    /// 방송 컨텍스트 (타겟층, RP 등)
    broadcast_context: String,
    /// 시스템 지시사항
    system_instructions: String,
}

impl PromptBuilder {
    pub fn new(config: &AppConfig) -> Self {
        let broadcast_context = config.to_prompt_context();

        let system_instructions = Self::build_system_instructions(config);

        Self {
            broadcast_context,
            system_instructions,
        }
    }

    fn build_system_instructions(config: &AppConfig) -> String {
        format!(
            r#"당신은 인터넷 방송 스트리머를 위한 실시간 대화 어시스턴트입니다.
방송인이 시청자들과 더 효과적으로 소통할 수 있도록 적절한 대화 스크립트를 제안합니다.

<instructions>
  <role>방송인의 대화 어시스턴트</role>
  <goal>시청자 참여도를 높이고 방송 품질을 향상시키는 자연스러운 대화 제안</goal>

  <guidelines>
    <item>방송인의 페르소나와 말투 스타일을 정확히 반영하세요</item>
    <item>시청자 채팅의 흐름과 분위기를 파악하여 적절한 타이밍의 반응을 제안하세요</item>
    <item>후원/구독 메시지에는 특별한 감사 표현을 포함하세요</item>
    <item>방송인이 이미 한 말과 중복되지 않도록 주의하세요</item>
    <item>너무 길지 않은, 자연스럽게 말할 수 있는 길이로 제안하세요</item>
    <item>피해야 할 주제를 절대 언급하지 마세요</item>
    <item>시청자 닉네임을 적절히 호명하여 친밀감을 높이세요</item>
  </guidelines>

  <avoid-topics>{}</avoid-topics>
</instructions>"#,
            config.streamer_rp.avoid_topics.join(", ")
        )
    }

    /// 전체 프롬프트 생성
    pub fn build(&self, chats: &[ChatMessage], utterances: &[StreamerUtterance]) -> String {
        let chat_history = self.format_chat_history(chats);
        let streamer_history = self.format_streamer_history(utterances);
        let recent_context = self.analyze_recent_context(chats);

        format!(
            r#"{}

{}

<conversation-history>
  <chat-messages>
{}
  </chat-messages>

  <streamer-speech-history>
{}
  </streamer-speech-history>
</conversation-history>

<recent-context>
{}
</recent-context>

<task>
위의 대화 맥락을 분석하고, 방송인이 지금 말하면 좋을 스크립트를 제안해주세요.
반드시 아래 형식으로 응답하세요:

<script>
[제안할 대사 - 방송인의 말투와 페르소나 반영]
</script>

<context>
[이 대사를 제안한 이유와 관련 채팅 맥락]
</context>

<priority>
[1-10 사이의 우선순위. 10이 가장 높음. 후원/구독 반응은 높은 우선순위]
</priority>
</task>"#,
            self.system_instructions,
            self.broadcast_context,
            chat_history,
            streamer_history,
            recent_context
        )
    }

    /// 채팅 기록 XML 포맷팅
    fn format_chat_history(&self, chats: &[ChatMessage]) -> String {
        chats
            .iter()
            .map(|chat| format!("    {}", chat.to_xml().replace('\n', "\n    ")))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// 방송인 발화 기록 XML 포맷팅
    fn format_streamer_history(&self, utterances: &[StreamerUtterance]) -> String {
        if utterances.is_empty() {
            return "    <note>아직 방송인 발화 기록 없음</note>".to_string();
        }

        utterances
            .iter()
            .map(|u| format!("    {}", u.to_xml().replace('\n', "\n    ")))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// 최근 컨텍스트 분석
    fn analyze_recent_context(&self, chats: &[ChatMessage]) -> String {
        if chats.is_empty() {
            return "<note>채팅 기록 없음</note>".to_string();
        }

        let mut context = Vec::new();

        // 후원/구독 메시지 확인
        let donations: Vec<_> = chats
            .iter()
            .filter(|c| c.donation_amount.is_some())
            .collect();

        if !donations.is_empty() {
            let latest = donations.last().unwrap();
            context.push(format!(
                "<pending-donation user=\"{}\" amount=\"{}\">감사 인사 필요</pending-donation>",
                latest.nickname,
                latest.donation_amount.unwrap()
            ));
        }

        // 자주 언급되는 주제 파악 (간단한 빈도 분석)
        let recent_chats: Vec<_> = chats.iter().rev().take(10).collect();
        if !recent_chats.is_empty() {
            let topics: Vec<_> = recent_chats.iter().map(|c| &c.content).collect();
            context.push(format!(
                "<recent-topics count=\"{}\">최근 {} 개의 채팅이 있습니다</recent-topics>",
                topics.len(),
                topics.len()
            ));
        }

        // 질문 형태의 채팅 확인
        let questions: Vec<_> = chats
            .iter()
            .rev()
            .take(10)
            .filter(|c| c.content.contains('?') || c.content.contains("뭐") || c.content.contains("어떻게"))
            .collect();

        if !questions.is_empty() {
            let q = questions.first().unwrap();
            context.push(format!(
                "<unanswered-question user=\"{}\">{}</unanswered-question>",
                q.nickname, q.content
            ));
        }

        if context.is_empty() {
            "<note>특별한 컨텍스트 없음. 일반 대화 진행</note>".to_string()
        } else {
            context.join("\n")
        }
    }
}
