//! 공유 이벤트 타입 정의
//! 여러 모듈 간에 주고받는 이벤트를 정의합니다.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// 채팅 메시지 이벤트
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    /// 고유 ID
    pub id: Uuid,
    /// 메시지 작성자 닉네임
    pub nickname: String,
    /// 사용자 ID (해시됨)
    pub user_id: String,
    /// 메시지 내용
    pub content: String,
    /// 타임스탬프
    pub timestamp: DateTime<Utc>,
    /// 뱃지 정보 (구독자, 매니저 등)
    pub badges: Vec<String>,
    /// 후원 금액 (후원 메시지인 경우)
    pub donation_amount: Option<u32>,
    /// 메시지 타입
    pub message_type: ChatMessageType,
}

/// 채팅 메시지 타입
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ChatMessageType {
    /// 일반 채팅
    Normal,
    /// 후원 채팅
    Donation,
    /// 구독 알림
    Subscription,
    /// 시스템 메시지
    System,
}

impl ChatMessage {
    pub fn new(nickname: String, user_id: String, content: String) -> Self {
        Self {
            id: Uuid::new_v4(),
            nickname,
            user_id,
            content,
            timestamp: Utc::now(),
            badges: vec![],
            donation_amount: None,
            message_type: ChatMessageType::Normal,
        }
    }

    /// XML 형식으로 변환
    pub fn to_xml(&self) -> String {
        let msg_type = match self.message_type {
            ChatMessageType::Normal => "chat",
            ChatMessageType::Donation => "donation",
            ChatMessageType::Subscription => "subscription",
            ChatMessageType::System => "system",
        };

        let donation = self
            .donation_amount
            .map(|a| format!(" donation=\"{}\"", a))
            .unwrap_or_default();

        format!(
            "<message type=\"{}\" time=\"{}\"{}>
  <user badges=\"{}\">{}</user>
  <content>{}</content>
</message>",
            msg_type,
            self.timestamp.format("%H:%M:%S"),
            donation,
            self.badges.join(","),
            self.nickname,
            self.content
        )
    }
}

/// 방송인 발화 이벤트 (STT로 인식된 음성)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamerUtterance {
    /// 고유 ID
    pub id: Uuid,
    /// 인식된 텍스트
    pub text: String,
    /// 시작 시간
    pub start_time: DateTime<Utc>,
    /// 종료 시간
    pub end_time: DateTime<Utc>,
    /// 신뢰도 (0.0 ~ 1.0)
    pub confidence: f32,
}

impl StreamerUtterance {
    pub fn new(text: String, confidence: f32) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            text,
            start_time: now,
            end_time: now,
            confidence,
        }
    }

    /// XML 형식으로 변환
    pub fn to_xml(&self) -> String {
        format!(
            "<streamer-speech time=\"{}\" confidence=\"{:.2}\">
  {}
</streamer-speech>",
            self.start_time.format("%H:%M:%S"),
            self.confidence,
            self.text
        )
    }
}

/// 생성된 스크립트 제안
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptSuggestion {
    /// 고유 ID
    pub id: Uuid,
    /// 제안된 스크립트
    pub script: String,
    /// 이 스크립트를 제안한 이유/맥락
    pub context: String,
    /// 생성 시간
    pub generated_at: DateTime<Utc>,
    /// 우선순위 (높을수록 중요)
    pub priority: u8,
    /// 관련 채팅 메시지 ID들
    pub related_chat_ids: Vec<Uuid>,
}

impl ScriptSuggestion {
    pub fn new(script: String, context: String, priority: u8) -> Self {
        Self {
            id: Uuid::new_v4(),
            script,
            context,
            generated_at: Utc::now(),
            priority,
            related_chat_ids: vec![],
        }
    }
}

/// 애플리케이션 내부 이벤트
#[derive(Debug, Clone)]
pub enum AppEvent {
    /// 새 채팅 메시지 수신
    ChatReceived(ChatMessage),
    /// 방송인 발화 인식됨
    UtteranceRecognized(StreamerUtterance),
    /// 새 스크립트 생성됨
    ScriptGenerated(ScriptSuggestion),
    /// 채팅 연결 상태 변경
    ChatConnectionChanged(ConnectionState),
    /// STT 상태 변경
    SttStateChanged(SttState),
    /// 사용자 입력 (TUI)
    UserInput(UserInputEvent),
    /// 애플리케이션 종료 요청
    Quit,
}

/// 연결 상태
#[derive(Debug, Clone, PartialEq)]
pub enum ConnectionState {
    Disconnected,
    Connecting,
    Connected,
    Reconnecting,
    Error(String),
}

/// STT 상태
#[derive(Debug, Clone, PartialEq)]
pub enum SttState {
    Idle,
    Listening,
    Processing,
    Error(String),
}

/// 사용자 입력 이벤트
#[derive(Debug, Clone)]
pub enum UserInputEvent {
    /// 설정 변경 요청
    ConfigChange,
    /// 스크립트 수동 요청
    RequestScript,
    /// 특정 스크립트 승인 (사용했음을 표시)
    ApproveScript(Uuid),
    /// 특정 스크립트 거부
    RejectScript(Uuid),
    /// 탭 변경
    TabChange(usize),
    /// 스크롤
    Scroll(i32),
}
