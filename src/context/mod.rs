//! 실시간 컨텍스트 관리 모듈
//! 채팅 메시지와 방송인 발화를 시간순으로 통합 관리합니다.

use std::collections::VecDeque;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::event::{ChatMessage, StreamerUtterance};

/// 타임라인 이벤트 타입
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TimelineEvent {
    /// 채팅 메시지
    Chat(ChatMessage),
    /// 방송인 발화
    Utterance(StreamerUtterance),
}

impl TimelineEvent {
    /// 이벤트 타임스탬프 가져오기
    pub fn timestamp(&self) -> DateTime<Utc> {
        match self {
            TimelineEvent::Chat(c) => c.timestamp,
            TimelineEvent::Utterance(u) => u.start_time,
        }
    }

    /// XML 형식으로 변환
    pub fn to_xml(&self) -> String {
        match self {
            TimelineEvent::Chat(c) => c.to_xml(),
            TimelineEvent::Utterance(u) => u.to_xml(),
        }
    }
}

/// 컨텍스트 매니저
/// 채팅과 발화를 시간순으로 통합 관리하여 LLM에 제공할 컨텍스트를 구성합니다.
pub struct ContextManager {
    /// 시간순 타임라인
    timeline: VecDeque<TimelineEvent>,
    /// 최대 보관 이벤트 수
    max_events: usize,
    /// 스크립트 사용 기록 (스크립트 ID -> 실제 발화 텍스트)
    script_usage: Vec<ScriptUsage>,
}

/// 스크립트 사용 기록
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptUsage {
    /// 제안된 스크립트 ID
    pub script_id: Uuid,
    /// 제안된 스크립트 내용
    pub suggested_script: String,
    /// 실제 방송인이 말한 내용 (STT 결과)
    pub actual_speech: String,
    /// 유사도 (0.0 ~ 1.0)
    pub similarity: f32,
    /// 기록 시간
    pub timestamp: DateTime<Utc>,
}

impl ContextManager {
    pub fn new(max_events: usize) -> Self {
        Self {
            timeline: VecDeque::with_capacity(max_events),
            max_events,
            script_usage: Vec::new(),
        }
    }

    /// 채팅 메시지 추가
    pub fn add_chat(&mut self, chat: ChatMessage) {
        self.add_event(TimelineEvent::Chat(chat));
    }

    /// 방송인 발화 추가
    pub fn add_utterance(&mut self, utterance: StreamerUtterance) {
        self.add_event(TimelineEvent::Utterance(utterance));
    }

    /// 이벤트 추가 (시간순 정렬 유지)
    fn add_event(&mut self, event: TimelineEvent) {
        // 대부분의 경우 최신 이벤트이므로 뒤에 추가
        self.timeline.push_back(event);

        // 용량 초과 시 오래된 것 제거
        if self.timeline.len() > self.max_events {
            self.timeline.pop_front();
        }
    }

    /// 최근 N개 이벤트 가져오기
    pub fn get_recent(&self, count: usize) -> Vec<&TimelineEvent> {
        self.timeline.iter().rev().take(count).collect()
    }

    /// 최근 채팅만 가져오기
    pub fn get_recent_chats(&self, count: usize) -> Vec<&ChatMessage> {
        self.timeline
            .iter()
            .rev()
            .filter_map(|e| match e {
                TimelineEvent::Chat(c) => Some(c),
                _ => None,
            })
            .take(count)
            .collect()
    }

    /// 최근 발화만 가져오기
    pub fn get_recent_utterances(&self, count: usize) -> Vec<&StreamerUtterance> {
        self.timeline
            .iter()
            .rev()
            .filter_map(|e| match e {
                TimelineEvent::Utterance(u) => Some(u),
                _ => None,
            })
            .take(count)
            .collect()
    }

    /// 스크립트 사용 기록 추가
    pub fn record_script_usage(
        &mut self,
        script_id: Uuid,
        suggested: &str,
        actual: &str,
    ) {
        let similarity = Self::calculate_similarity(suggested, actual);

        let usage = ScriptUsage {
            script_id,
            suggested_script: suggested.to_string(),
            actual_speech: actual.to_string(),
            similarity,
            timestamp: Utc::now(),
        };

        self.script_usage.push(usage);

        // 최대 100개 보관
        if self.script_usage.len() > 100 {
            self.script_usage.remove(0);
        }
    }

    /// 간단한 유사도 계산 (Jaccard similarity)
    fn calculate_similarity(a: &str, b: &str) -> f32 {
        let a_chars: std::collections::HashSet<char> = a.chars().collect();
        let b_chars: std::collections::HashSet<char> = b.chars().collect();

        let intersection = a_chars.intersection(&b_chars).count();
        let union = a_chars.union(&b_chars).count();

        if union == 0 {
            0.0
        } else {
            intersection as f32 / union as f32
        }
    }

    /// LLM용 컨텍스트 XML 생성
    pub fn to_xml_context(&self, max_events: usize) -> String {
        let events: Vec<_> = self.timeline.iter().rev().take(max_events).collect();

        let mut xml = String::from("<timeline>\n");

        for event in events.iter().rev() {
            xml.push_str("  ");
            xml.push_str(&event.to_xml().replace('\n', "\n  "));
            xml.push('\n');
        }

        xml.push_str("</timeline>");
        xml
    }

    /// 최근 스크립트 사용 패턴 분석
    pub fn analyze_script_usage(&self) -> ScriptUsageAnalysis {
        if self.script_usage.is_empty() {
            return ScriptUsageAnalysis::default();
        }

        let total = self.script_usage.len();
        let avg_similarity: f32 = self.script_usage.iter().map(|u| u.similarity).sum::<f32>() / total as f32;

        // 높은 유사도 (스크립트를 거의 그대로 사용)
        let high_similarity_count = self.script_usage.iter().filter(|u| u.similarity > 0.7).count();

        // 낮은 유사도 (스크립트를 많이 변형)
        let low_similarity_count = self.script_usage.iter().filter(|u| u.similarity < 0.3).count();

        ScriptUsageAnalysis {
            total_scripts: total,
            average_similarity: avg_similarity,
            high_similarity_ratio: high_similarity_count as f32 / total as f32,
            low_similarity_ratio: low_similarity_count as f32 / total as f32,
        }
    }
}

/// 스크립트 사용 패턴 분석 결과
#[derive(Debug, Clone, Default)]
pub struct ScriptUsageAnalysis {
    /// 총 스크립트 수
    pub total_scripts: usize,
    /// 평균 유사도
    pub average_similarity: f32,
    /// 높은 유사도 비율 (거의 그대로 사용)
    pub high_similarity_ratio: f32,
    /// 낮은 유사도 비율 (많이 변형)
    pub low_similarity_ratio: f32,
}

impl ScriptUsageAnalysis {
    /// XML 형식으로 변환 (프롬프트용)
    pub fn to_xml(&self) -> String {
        format!(
            r#"<script-usage-pattern>
  <total-used>{}</total-used>
  <average-similarity>{:.2}</average-similarity>
  <verbatim-usage-ratio>{:.2}</verbatim-usage-ratio>
  <modified-usage-ratio>{:.2}</modified-usage-ratio>
  <note>방송인은 스크립트를 {}</note>
</script-usage-pattern>"#,
            self.total_scripts,
            self.average_similarity,
            self.high_similarity_ratio,
            self.low_similarity_ratio,
            if self.average_similarity > 0.6 {
                "대체로 그대로 사용하는 편입니다"
            } else if self.average_similarity > 0.3 {
                "적당히 변형하여 사용하는 편입니다"
            } else {
                "자신만의 방식으로 많이 변형하는 편입니다"
            }
        )
    }
}
