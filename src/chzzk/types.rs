//! 치지직 API 타입 정의

use serde::{Deserialize, Serialize};

/// 라이브 상세 정보 응답
#[derive(Debug, Clone, Deserialize)]
pub struct LiveDetailResponse {
    pub code: i32,
    pub message: Option<String>,
    pub content: Option<LiveDetail>,
}

/// 라이브 상세 정보
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveDetail {
    pub live_id: Option<i64>,
    pub live_title: Option<String>,
    pub status: String,
    pub live_polling_status_json: Option<String>,
    pub chat_channel_id: Option<String>,
    pub channel: Option<ChannelInfo>,
}

/// 채널 정보
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelInfo {
    pub channel_id: String,
    pub channel_name: String,
    pub channel_image_url: Option<String>,
}

/// 채팅 액세스 토큰 응답
#[derive(Debug, Clone, Deserialize)]
pub struct AccessTokenResponse {
    pub code: i32,
    pub message: Option<String>,
    pub content: Option<AccessTokenContent>,
}

/// 액세스 토큰 컨텐츠
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessTokenContent {
    pub access_token: String,
    pub temporary_restrict: Option<TemporaryRestrict>,
    pub real_name_auth: Option<bool>,
    pub extra_token: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemporaryRestrict {
    pub temporary_restrict: bool,
    pub duration: Option<i64>,
}

/// WebSocket 메시지 래퍼
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WsMessage {
    pub cmd: i32,
    pub ver: Option<String>,
    pub bdy: Option<serde_json::Value>,
    pub tid: Option<String>,
    pub cid: Option<String>,
    pub svcid: Option<String>,
}

/// 채팅 메시지 본문
#[derive(Debug, Clone, Deserialize)]
pub struct ChatMessageBody {
    /// 메시지 내용
    pub msg: Option<String>,
    /// 발신자 ID (해시)
    pub uid: Option<String>,
    /// 프로필 정보
    pub profile: Option<serde_json::Value>,
    /// 메시지 시간
    pub msgTime: Option<i64>,
    /// 메시지 타입 번호
    pub msgTypeCode: Option<i32>,
    /// 부가 정보 (후원 등)
    pub extras: Option<serde_json::Value>,
}

/// 프로필 정보
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatProfile {
    pub nickname: Option<String>,
    pub profile_image_url: Option<String>,
    pub user_id_hash: Option<String>,
    pub badge: Option<serde_json::Value>,
    pub title: Option<serde_json::Value>,
    pub activity_badges: Option<Vec<serde_json::Value>>,
    pub verified_mark: Option<bool>,
}

/// 후원(도네이션) 정보
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DonationExtras {
    #[serde(rename = "payAmount")]
    pub pay_amount: Option<i32>,
    #[serde(rename = "donationType")]
    pub donation_type: Option<String>,
    #[serde(rename = "weeklyRank")]
    pub weekly_rank: Option<i32>,
}

/// WebSocket 명령 코드
pub mod cmd {
    /// 핑 (클라이언트 → 서버)
    pub const PING: i32 = 0;
    /// 퐁 (서버 → 클라이언트)
    pub const PONG: i32 = 10000;
    /// 연결 요청
    pub const CONNECT: i32 = 100;
    /// 연결 성공 응답
    pub const CONNECTED: i32 = 10100;
    /// 채팅 메시지 수신
    pub const CHAT: i32 = 93101;
    /// 후원 메시지
    pub const DONATION: i32 = 93102;
    /// 최근 채팅 내역 (연결 시)
    pub const RECENT_CHAT: i32 = 15101;
    /// 공지 메시지
    pub const NOTICE: i32 = 93103;
}

impl WsMessage {
    /// 연결 요청 메시지 생성
    pub fn connect(chat_channel_id: &str, access_token: &str, extra_token: Option<&str>) -> Self {
        let bdy = serde_json::json!({
            "accTkn": access_token,
            "auth": "READ",
            "devType": 2001,
            "uid": null,
            "extraToken": extra_token.unwrap_or("")
        });

        Self {
            cmd: cmd::CONNECT,
            ver: Some("2".to_string()),
            bdy: Some(bdy),
            tid: Some("1".to_string()),
            cid: Some(chat_channel_id.to_string()),
            svcid: Some("game".to_string()),
        }
    }

    /// 핑 메시지 생성
    pub fn ping() -> Self {
        Self {
            cmd: cmd::PING,
            ver: Some("2".to_string()),
            bdy: None,
            tid: None,
            cid: None,
            svcid: None,
        }
    }
}
