//! 치지직 토크 어시스턴트
//!
//! 인터넷 방송 스트리머를 위한 실시간 대화 스크립트 생성 도구입니다.
//! - 치지직 채팅 실시간 연동
//! - 방송인 음성 인식 (STT)
//! - AI 기반 스크립트 생성
//! - ratatui TUI 인터페이스

mod chzzk;
mod config;
mod context;
mod event;
mod llm;
mod stt;
mod tui;

use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use crossterm::event::{self as ct_event, Event, KeyCode, KeyModifiers};
use tokio::sync::{broadcast, RwLock};
use tracing::{error, info, warn};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use chzzk::ChzzkChatClient;
use config::AppConfig;
use context::ContextManager;
use event::{AppEvent, ConnectionState, SttState};
use llm::ScriptEngine;
use stt::SttManager;
use tui::{init_terminal, restore_terminal, App, TabIndex};

#[tokio::main]
async fn main() -> Result<()> {
    // 로깅 초기화
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "chz_talk_assistant=info".into()),
        )
        .with(tracing_subscriber::fmt::layer().with_target(false))
        .init();

    info!("치지직 토크 어시스턴트 시작");

    // 설정 로드 또는 생성
    let config_path = AppConfig::default_path();
    let config = if config_path.exists() {
        info!("설정 파일 로드: {:?}", config_path);
        AppConfig::load(&config_path)?
    } else {
        warn!("설정 파일이 없습니다. 기본 설정으로 시작합니다.");
        let default_config = AppConfig::default();
        default_config.save(&config_path)?;
        info!("기본 설정 파일 생성: {:?}", config_path);
        default_config
    };

    // 설정 검증
    if config.chzzk.channel_id.is_empty() {
        eprintln!("\n설정 파일에 채널 ID가 없습니다.");
        eprintln!("설정 파일 위치: {:?}", config_path);
        eprintln!("\nconfig.toml 파일을 편집하여 다음을 설정하세요:");
        eprintln!("  - chzzk.channel_id: 치지직 채널 ID");
        eprintln!("  - llm.api_key: Anthropic API 키");
        eprintln!("  - stt.model_path: Whisper 모델 경로");
        eprintln!("\n예시 설정:\n");
        println!("{}", toml::to_string_pretty(&config)?);
        return Ok(());
    }

    // 이벤트 브로드캐스트 채널
    let (event_tx, _) = broadcast::channel::<AppEvent>(256);

    // 컨텍스트 매니저
    let context_manager = Arc::new(RwLock::new(ContextManager::new(200)));

    // 치지직 채팅 클라이언트
    let mut chat_client = ChzzkChatClient::new(config.chzzk.clone(), event_tx.clone());

    // STT 매니저 (옵션)
    let mut stt_manager = if config.stt.model_path.exists() {
        Some(SttManager::new(config.stt.clone(), event_tx.clone()))
    } else {
        warn!(
            "Whisper 모델을 찾을 수 없습니다: {:?}",
            config.stt.model_path
        );
        warn!("STT 기능이 비활성화됩니다.");
        None
    };

    // LLM 스크립트 엔진 (API 키가 있으면)
    let script_engine = if !config.llm.api_key.is_empty() {
        match ScriptEngine::new(&config, event_tx.clone()) {
            Ok(engine) => Some(Arc::new(engine)),
            Err(e) => {
                error!("LLM 엔진 초기화 실패: {}", e);
                None
            }
        }
    } else {
        warn!("LLM API 키가 없습니다. 스크립트 생성 기능이 비활성화됩니다.");
        None
    };

    // TUI 초기화
    let mut terminal = init_terminal()?;
    let mut app = App::new();

    // 채팅 연결 시작
    if let Err(e) = chat_client.connect().await {
        error!("채팅 연결 실패: {}", e);
        app.chat_state = ConnectionState::Error(e.to_string());
    }

    // STT 시작
    if let Some(ref mut stt) = stt_manager {
        if let Err(e) = stt.start().await {
            error!("STT 시작 실패: {}", e);
            app.stt_state = SttState::Error(e.to_string());
        }
    }

    // 이벤트 수신자
    let mut event_rx = event_tx.subscribe();

    // 메인 루프
    loop {
        // UI 렌더링
        terminal.draw(|f| app.render(f))?;

        // 이벤트 처리 (100ms 타임아웃)
        let timeout = Duration::from_millis(100);

        tokio::select! {
            // 키보드 입력
            _ = tokio::time::sleep(Duration::from_millis(10)) => {
                if ct_event::poll(timeout)? {
                    if let Event::Key(key) = ct_event::read()? {
                        match key.code {
                            KeyCode::Char('q') => {
                                app.should_quit = true;
                            }
                            KeyCode::Char('1') => {
                                app.current_tab = TabIndex::Main;
                            }
                            KeyCode::Char('2') => {
                                app.current_tab = TabIndex::Scripts;
                            }
                            KeyCode::Char('3') => {
                                app.current_tab = TabIndex::Settings;
                            }
                            KeyCode::Tab => {
                                if key.modifiers.contains(KeyModifiers::SHIFT) {
                                    app.prev_tab();
                                } else {
                                    app.next_tab();
                                }
                            }
                            KeyCode::Char('j') => {
                                if let Some(ref mut idx) = app.selected_script {
                                    if *idx < app.scripts.len().saturating_sub(1) {
                                        *idx += 1;
                                    }
                                } else if !app.scripts.is_empty() {
                                    app.selected_script = Some(0);
                                }
                            }
                            KeyCode::Char('k') => {
                                if let Some(ref mut idx) = app.selected_script {
                                    if *idx > 0 {
                                        *idx -= 1;
                                    }
                                }
                            }
                            KeyCode::Char('r') => {
                                // 스크립트 재생성 요청
                                if let Some(ref engine) = script_engine {
                                    let engine = Arc::clone(engine);
                                    tokio::spawn(async move {
                                        if let Err(e) = engine.generate_script().await {
                                            error!("스크립트 생성 실패: {}", e);
                                        }
                                    });
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }

            // 앱 이벤트 처리
            event = event_rx.recv() => {
                match event {
                    Ok(AppEvent::ChatReceived(msg)) => {
                        // 컨텍스트에 추가
                        context_manager.write().await.add_chat(msg.clone());

                        // LLM 엔진에 추가
                        if let Some(ref engine) = script_engine {
                            engine.add_chat(msg.clone()).await;
                        }

                        // UI 업데이트
                        app.add_chat(msg);
                    }
                    Ok(AppEvent::UtteranceRecognized(utterance)) => {
                        context_manager.write().await.add_utterance(utterance.clone());

                        if let Some(ref engine) = script_engine {
                            engine.add_utterance(utterance.clone()).await;
                        }

                        app.add_utterance(utterance);
                    }
                    Ok(AppEvent::ScriptGenerated(script)) => {
                        app.add_script(script);
                    }
                    Ok(AppEvent::ChatConnectionChanged(state)) => {
                        app.chat_state = state;
                    }
                    Ok(AppEvent::SttStateChanged(state)) => {
                        app.stt_state = state;
                    }
                    Ok(AppEvent::Quit) => {
                        app.should_quit = true;
                    }
                    _ => {}
                }
            }
        }

        // 종료 체크
        if app.should_quit {
            break;
        }
    }

    // 정리
    info!("애플리케이션 종료 중...");

    chat_client.disconnect().await;

    if let Some(ref mut stt) = stt_manager {
        stt.stop().await;
    }

    restore_terminal(&mut terminal)?;

    info!("치지직 토크 어시스턴트 종료");
    Ok(())
}
