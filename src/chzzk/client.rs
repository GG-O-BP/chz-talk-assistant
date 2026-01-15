//! 치지직 채팅 WebSocket 클라이언트

use std::sync::Arc;

use anyhow::{anyhow, Result};
use futures::{SinkExt, StreamExt};
use tokio::sync::{broadcast, mpsc, RwLock};
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tracing::{debug, error, info, warn};

use super::types::*;
use crate::config::ChzzkConfig;
use crate::event::{AppEvent, ChatMessage, ChatMessageType, ConnectionState};

const CHZZK_API_BASE: &str = "https://api.chzzk.naver.com";
const GAME_API_BASE: &str = "https://comm-api.game.naver.com/nng_main";
const CHAT_WS_URL: &str = "wss://kr-ss1.chat.naver.com/chat";

/// 치지직 채팅 클라이언트
pub struct ChzzkChatClient {
    config: ChzzkConfig,
    http_client: reqwest::Client,
    state: Arc<RwLock<ConnectionState>>,
    event_tx: broadcast::Sender<AppEvent>,
    shutdown_tx: Option<mpsc::Sender<()>>,
}

impl ChzzkChatClient {
    /// 새 클라이언트 생성
    pub fn new(config: ChzzkConfig, event_tx: broadcast::Sender<AppEvent>) -> Self {
        let http_client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
            .build()
            .expect("Failed to create HTTP client");

        Self {
            config,
            http_client,
            state: Arc::new(RwLock::new(ConnectionState::Disconnected)),
            event_tx,
            shutdown_tx: None,
        }
    }

    /// 현재 연결 상태 가져오기
    pub async fn get_state(&self) -> ConnectionState {
        self.state.read().await.clone()
    }

    /// 라이브 상세 정보 가져오기
    async fn get_live_detail(&self) -> Result<LiveDetail> {
        let url = format!(
            "{}/service/v3/channels/{}/live-detail",
            CHZZK_API_BASE, self.config.channel_id
        );

        let response: LiveDetailResponse = self.http_client.get(&url).send().await?.json().await?;

        response
            .content
            .ok_or_else(|| anyhow!("Live detail not found"))
    }

    /// 채팅 액세스 토큰 가져오기
    async fn get_access_token(&self, chat_channel_id: &str) -> Result<AccessTokenContent> {
        let url = format!(
            "{}/v1/chats/access-token?channelId={}&chatType=STREAMING",
            GAME_API_BASE, chat_channel_id
        );

        let mut req = self.http_client.get(&url);

        // 쿠키가 있으면 추가 (로그인 사용자용)
        if let (Some(aut), Some(ses)) = (&self.config.nid_aut, &self.config.nid_ses) {
            req = req.header("Cookie", format!("NID_AUT={}; NID_SES={}", aut, ses));
        }

        let response: AccessTokenResponse = req.send().await?.json().await?;

        response
            .content
            .ok_or_else(|| anyhow!("Failed to get access token"))
    }

    /// 채팅 연결 시작
    pub async fn connect(&mut self) -> Result<()> {
        // 이미 연결 중이면 무시
        let current_state = self.state.read().await.clone();
        if matches!(
            current_state,
            ConnectionState::Connected | ConnectionState::Connecting
        ) {
            return Ok(());
        }

        // 상태 변경
        *self.state.write().await = ConnectionState::Connecting;
        let _ = self
            .event_tx
            .send(AppEvent::ChatConnectionChanged(ConnectionState::Connecting));

        // 라이브 정보 가져오기
        let live_detail = self.get_live_detail().await?;

        let chat_channel_id = live_detail
            .chat_channel_id
            .ok_or_else(|| anyhow!("No chat channel ID - is the stream live?"))?;

        info!("Chat channel ID: {}", chat_channel_id);

        // 액세스 토큰 가져오기
        let token_info = self.get_access_token(&chat_channel_id).await?;
        info!("Got access token");

        // WebSocket 연결
        let (ws_stream, _) = connect_async(CHAT_WS_URL).await?;
        info!("WebSocket connected");

        let (mut ws_tx, mut ws_rx) = ws_stream.split();

        // 연결 메시지 전송
        let connect_msg = WsMessage::connect(
            &chat_channel_id,
            &token_info.access_token,
            token_info.extra_token.as_deref(),
        );
        let msg_json = serde_json::to_string(&connect_msg)?;
        ws_tx.send(Message::Text(msg_json.into())).await?;

        // 셧다운 채널 생성
        let (shutdown_tx, mut shutdown_rx) = mpsc::channel::<()>(1);
        self.shutdown_tx = Some(shutdown_tx);

        let state = Arc::clone(&self.state);
        let event_tx = self.event_tx.clone();

        // 메시지 수신 태스크
        tokio::spawn(async move {
            let mut ping_interval = tokio::time::interval(tokio::time::Duration::from_secs(20));

            loop {
                tokio::select! {
                    // 셧다운 신호
                    _ = shutdown_rx.recv() => {
                        info!("Shutdown signal received");
                        break;
                    }

                    // 핑 전송
                    _ = ping_interval.tick() => {
                        let ping_msg = WsMessage::ping();
                        if let Ok(msg_json) = serde_json::to_string(&ping_msg) {
                            if ws_tx.send(Message::Text(msg_json.into())).await.is_err() {
                                error!("Failed to send ping");
                                break;
                            }
                        }
                    }

                    // 메시지 수신
                    msg = ws_rx.next() => {
                        match msg {
                            Some(Ok(Message::Text(text))) => {
                                if let Err(e) = Self::handle_message(&text, &event_tx, &state).await {
                                    warn!("Error handling message: {}", e);
                                }
                            }
                            Some(Ok(Message::Close(_))) => {
                                info!("WebSocket closed by server");
                                *state.write().await = ConnectionState::Disconnected;
                                let _ = event_tx.send(AppEvent::ChatConnectionChanged(ConnectionState::Disconnected));
                                break;
                            }
                            Some(Err(e)) => {
                                error!("WebSocket error: {}", e);
                                *state.write().await = ConnectionState::Error(e.to_string());
                                let _ = event_tx.send(AppEvent::ChatConnectionChanged(
                                    ConnectionState::Error(e.to_string())
                                ));
                                break;
                            }
                            None => {
                                info!("WebSocket stream ended");
                                break;
                            }
                            _ => {}
                        }
                    }
                }
            }

            info!("Chat client task ended");
        });

        Ok(())
    }

    /// WebSocket 메시지 처리
    async fn handle_message(
        text: &str,
        event_tx: &broadcast::Sender<AppEvent>,
        state: &Arc<RwLock<ConnectionState>>,
    ) -> Result<()> {
        let ws_msg: WsMessage = serde_json::from_str(text)?;

        match ws_msg.cmd {
            cmd::PONG => {
                debug!("Received PONG");
            }
            cmd::CONNECTED => {
                info!("Chat connected successfully");
                *state.write().await = ConnectionState::Connected;
                let _ = event_tx.send(AppEvent::ChatConnectionChanged(ConnectionState::Connected));
            }
            cmd::CHAT | cmd::RECENT_CHAT => {
                if let Some(bdy) = ws_msg.bdy {
                    Self::process_chat_messages(&bdy, event_tx, ChatMessageType::Normal)?;
                }
            }
            cmd::DONATION => {
                if let Some(bdy) = ws_msg.bdy {
                    Self::process_chat_messages(&bdy, event_tx, ChatMessageType::Donation)?;
                }
            }
            cmd::NOTICE => {
                debug!("Received notice message");
            }
            _ => {
                debug!("Unknown cmd: {}", ws_msg.cmd);
            }
        }

        Ok(())
    }

    /// 채팅 메시지 처리
    fn process_chat_messages(
        bdy: &serde_json::Value,
        event_tx: &broadcast::Sender<AppEvent>,
        msg_type: ChatMessageType,
    ) -> Result<()> {
        // bdy가 배열인 경우 (최근 채팅 또는 일반 채팅)
        let messages = if let Some(arr) = bdy.as_array() {
            arr.clone()
        } else {
            vec![bdy.clone()]
        };

        for msg_value in messages {
            // 프로필 파싱
            let profile = msg_value
                .get("profile")
                .and_then(|p| p.as_str())
                .and_then(|s| serde_json::from_str::<ChatProfile>(s).ok());

            let nickname = profile
                .as_ref()
                .and_then(|p| p.nickname.clone())
                .unwrap_or_else(|| "익명".to_string());

            let user_id = profile
                .as_ref()
                .and_then(|p| p.user_id_hash.clone())
                .unwrap_or_else(|| "unknown".to_string());

            let content = msg_value
                .get("msg")
                .and_then(|m| m.as_str())
                .unwrap_or("")
                .to_string();

            if content.is_empty() {
                continue;
            }

            // 후원 정보 파싱
            let donation_amount = if msg_type == ChatMessageType::Donation {
                msg_value
                    .get("extras")
                    .and_then(|e| e.as_str())
                    .and_then(|s| serde_json::from_str::<DonationExtras>(s).ok())
                    .and_then(|d| d.pay_amount.map(|a| a as u32))
            } else {
                None
            };

            let mut chat_msg = ChatMessage::new(nickname, user_id, content);
            chat_msg.message_type = msg_type.clone();
            chat_msg.donation_amount = donation_amount;

            // 뱃지 파싱
            if let Some(profile) = profile {
                if let Some(badges) = profile.activity_badges {
                    chat_msg.badges = badges
                        .iter()
                        .filter_map(|b| b.get("badgeName").and_then(|n| n.as_str()))
                        .map(|s| s.to_string())
                        .collect();
                }
            }

            let _ = event_tx.send(AppEvent::ChatReceived(chat_msg));
        }

        Ok(())
    }

    /// 연결 종료
    pub async fn disconnect(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(()).await;
        }
        *self.state.write().await = ConnectionState::Disconnected;
    }
}
