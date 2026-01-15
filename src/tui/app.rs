//! TUI 애플리케이션 상태 및 렌더링

use std::collections::VecDeque;

use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph, Tabs, Wrap},
    Frame,
};

use crate::event::{ChatMessage, ChatMessageType, ConnectionState, ScriptSuggestion, SttState, StreamerUtterance};

/// 탭 인덱스
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TabIndex {
    Main = 0,
    Scripts = 1,
    Settings = 2,
}

/// TUI 앱 상태
pub struct App {
    /// 현재 탭
    pub current_tab: TabIndex,
    /// 채팅 메시지 목록
    pub chat_messages: VecDeque<ChatMessage>,
    /// 방송인 발화 목록
    pub utterances: VecDeque<StreamerUtterance>,
    /// 스크립트 제안 목록
    pub scripts: VecDeque<ScriptSuggestion>,
    /// 채팅 연결 상태
    pub chat_state: ConnectionState,
    /// STT 상태
    pub stt_state: SttState,
    /// 채팅 스크롤 오프셋
    pub chat_scroll: usize,
    /// 스크립트 스크롤 오프셋
    pub script_scroll: usize,
    /// 선택된 스크립트 인덱스
    pub selected_script: Option<usize>,
    /// 최대 표시 메시지 수
    pub max_messages: usize,
    /// 종료 플래그
    pub should_quit: bool,
}

impl App {
    pub fn new() -> Self {
        Self {
            current_tab: TabIndex::Main,
            chat_messages: VecDeque::new(),
            utterances: VecDeque::new(),
            scripts: VecDeque::new(),
            chat_state: ConnectionState::Disconnected,
            stt_state: SttState::Idle,
            chat_scroll: 0,
            script_scroll: 0,
            selected_script: None,
            max_messages: 100,
            should_quit: false,
        }
    }

    /// 채팅 메시지 추가
    pub fn add_chat(&mut self, msg: ChatMessage) {
        self.chat_messages.push_back(msg);
        if self.chat_messages.len() > self.max_messages {
            self.chat_messages.pop_front();
        }
        // 자동 스크롤
        self.chat_scroll = self.chat_messages.len().saturating_sub(1);
    }

    /// 발화 추가
    pub fn add_utterance(&mut self, utterance: StreamerUtterance) {
        self.utterances.push_back(utterance);
        if self.utterances.len() > 50 {
            self.utterances.pop_front();
        }
    }

    /// 스크립트 추가
    pub fn add_script(&mut self, script: ScriptSuggestion) {
        self.scripts.push_front(script);
        if self.scripts.len() > 20 {
            self.scripts.pop_back();
        }
    }

    /// 다음 탭으로 전환
    pub fn next_tab(&mut self) {
        self.current_tab = match self.current_tab {
            TabIndex::Main => TabIndex::Scripts,
            TabIndex::Scripts => TabIndex::Settings,
            TabIndex::Settings => TabIndex::Main,
        };
    }

    /// 이전 탭으로 전환
    pub fn prev_tab(&mut self) {
        self.current_tab = match self.current_tab {
            TabIndex::Main => TabIndex::Settings,
            TabIndex::Scripts => TabIndex::Main,
            TabIndex::Settings => TabIndex::Scripts,
        };
    }

    /// UI 렌더링
    pub fn render(&self, frame: &mut Frame) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3), // 탭 바
                Constraint::Min(0),    // 메인 컨텐츠
                Constraint::Length(3), // 상태 바
            ])
            .split(frame.area());

        self.render_tabs(frame, chunks[0]);
        self.render_content(frame, chunks[1]);
        self.render_status_bar(frame, chunks[2]);
    }

    /// 탭 바 렌더링
    fn render_tabs(&self, frame: &mut Frame, area: Rect) {
        let titles = vec!["메인 [1]", "스크립트 [2]", "설정 [3]"];
        let tabs = Tabs::new(titles)
            .block(Block::default().borders(Borders::ALL).title("치지직 토크 어시스턴트"))
            .select(self.current_tab as usize)
            .style(Style::default().fg(Color::White))
            .highlight_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD));

        frame.render_widget(tabs, area);
    }

    /// 메인 컨텐츠 렌더링
    fn render_content(&self, frame: &mut Frame, area: Rect) {
        match self.current_tab {
            TabIndex::Main => self.render_main_view(frame, area),
            TabIndex::Scripts => self.render_scripts_view(frame, area),
            TabIndex::Settings => self.render_settings_view(frame, area),
        }
    }

    /// 메인 뷰 (채팅 + 발화 + 현재 스크립트)
    fn render_main_view(&self, frame: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(50), // 채팅
                Constraint::Percentage(50), // 오른쪽 패널
            ])
            .split(area);

        // 채팅 패널
        self.render_chat_panel(frame, chunks[0]);

        // 오른쪽 패널 (발화 + 스크립트)
        let right_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Percentage(40), // 발화
                Constraint::Percentage(60), // 현재 스크립트
            ])
            .split(chunks[1]);

        self.render_utterance_panel(frame, right_chunks[0]);
        self.render_current_script_panel(frame, right_chunks[1]);
    }

    /// 채팅 패널 렌더링
    fn render_chat_panel(&self, frame: &mut Frame, area: Rect) {
        let items: Vec<ListItem> = self
            .chat_messages
            .iter()
            .map(|msg| {
                let (prefix_color, prefix) = match msg.message_type {
                    ChatMessageType::Normal => (Color::Cyan, ""),
                    ChatMessageType::Donation => (Color::Yellow, "$ "),
                    ChatMessageType::Subscription => (Color::Magenta, "* "),
                    ChatMessageType::System => (Color::Gray, "! "),
                };

                let donation_text = msg
                    .donation_amount
                    .map(|a| format!(" [{}원]", a))
                    .unwrap_or_default();

                let line = Line::from(vec![
                    Span::styled(
                        format!("[{}] ", msg.timestamp.format("%H:%M:%S")),
                        Style::default().fg(Color::DarkGray),
                    ),
                    Span::styled(prefix, Style::default().fg(prefix_color)),
                    Span::styled(
                        format!("{}{}: ", msg.nickname, donation_text),
                        Style::default().fg(prefix_color).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(&msg.content, Style::default().fg(Color::White)),
                ]);

                ListItem::new(line)
            })
            .collect();

        let chat_list = List::new(items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(format!("채팅 ({} 메시지)", self.chat_messages.len())),
            )
            .style(Style::default());

        frame.render_widget(chat_list, area);
    }

    /// 발화 패널 렌더링
    fn render_utterance_panel(&self, frame: &mut Frame, area: Rect) {
        let items: Vec<ListItem> = self
            .utterances
            .iter()
            .rev()
            .take(10)
            .map(|u| {
                let line = Line::from(vec![
                    Span::styled(
                        format!("[{}] ", u.start_time.format("%H:%M:%S")),
                        Style::default().fg(Color::DarkGray),
                    ),
                    Span::styled("나: ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                    Span::styled(&u.text, Style::default().fg(Color::White)),
                ]);
                ListItem::new(line)
            })
            .collect();

        let list = List::new(items).block(
            Block::default()
                .borders(Borders::ALL)
                .title("내 발화 (STT)"),
        );

        frame.render_widget(list, area);
    }

    /// 현재 스크립트 패널 렌더링
    fn render_current_script_panel(&self, frame: &mut Frame, area: Rect) {
        let content = if let Some(script) = self.scripts.front() {
            format!(
                "우선순위: {}/10\n\n\"{}\"\n\n맥락: {}",
                script.priority, script.script, script.context
            )
        } else {
            "스크립트 제안이 없습니다.\n\n채팅이 쌓이면 자동으로 생성됩니다.".to_string()
        };

        let paragraph = Paragraph::new(content)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("추천 스크립트")
                    .border_style(Style::default().fg(Color::Yellow)),
            )
            .wrap(Wrap { trim: true })
            .style(Style::default().fg(Color::White));

        frame.render_widget(paragraph, area);
    }

    /// 스크립트 목록 뷰 렌더링
    fn render_scripts_view(&self, frame: &mut Frame, area: Rect) {
        let items: Vec<ListItem> = self
            .scripts
            .iter()
            .enumerate()
            .map(|(i, script)| {
                let style = if Some(i) == self.selected_script {
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };

                let time = script.generated_at.format("%H:%M:%S");
                let line = Line::from(vec![
                    Span::styled(format!("[{}] ", time), Style::default().fg(Color::DarkGray)),
                    Span::styled(format!("P{} ", script.priority), Style::default().fg(Color::Cyan)),
                    Span::styled(&script.script, style),
                ]);

                ListItem::new(line)
            })
            .collect();

        let list = List::new(items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("스크립트 히스토리 (j/k로 이동, Enter로 선택)"),
            )
            .highlight_style(Style::default().add_modifier(Modifier::REVERSED));

        frame.render_widget(list, area);
    }

    /// 설정 뷰 렌더링
    fn render_settings_view(&self, frame: &mut Frame, area: Rect) {
        let text = r#"
설정 화면 (개발 중)

[키보드 단축키]
  1, 2, 3     : 탭 전환
  Tab         : 다음 탭
  Shift+Tab   : 이전 탭
  j/k         : 스크롤 (스크립트 탭)
  Enter       : 스크립트 선택
  q           : 종료
  r           : 스크립트 재생성 요청

[연결 정보]
  채팅 상태: {chat_state}
  STT 상태: {stt_state}
"#;

        let chat_state_str = format!("{:?}", self.chat_state);
        let stt_state_str = format!("{:?}", self.stt_state);

        let content = text
            .replace("{chat_state}", &chat_state_str)
            .replace("{stt_state}", &stt_state_str);

        let paragraph = Paragraph::new(content)
            .block(Block::default().borders(Borders::ALL).title("설정"))
            .wrap(Wrap { trim: true });

        frame.render_widget(paragraph, area);
    }

    /// 상태 바 렌더링
    fn render_status_bar(&self, frame: &mut Frame, area: Rect) {
        let chat_status = match &self.chat_state {
            ConnectionState::Connected => Span::styled("● 연결됨", Style::default().fg(Color::Green)),
            ConnectionState::Connecting => Span::styled("● 연결 중...", Style::default().fg(Color::Yellow)),
            ConnectionState::Disconnected => Span::styled("○ 연결 끊김", Style::default().fg(Color::Red)),
            ConnectionState::Reconnecting => Span::styled("● 재연결 중...", Style::default().fg(Color::Yellow)),
            ConnectionState::Error(e) => Span::styled(format!("● 오류: {}", e), Style::default().fg(Color::Red)),
        };

        let stt_status = match &self.stt_state {
            SttState::Listening => Span::styled("🎤 녹음 중", Style::default().fg(Color::Green)),
            SttState::Processing => Span::styled("🎤 처리 중...", Style::default().fg(Color::Yellow)),
            SttState::Idle => Span::styled("🎤 대기", Style::default().fg(Color::Gray)),
            SttState::Error(e) => Span::styled(format!("🎤 오류: {}", e), Style::default().fg(Color::Red)),
        };

        let status_line = Line::from(vec![
            Span::raw(" 채팅: "),
            chat_status,
            Span::raw(" | STT: "),
            stt_status,
            Span::raw(" | "),
            Span::styled("q: 종료", Style::default().fg(Color::DarkGray)),
        ]);

        let paragraph = Paragraph::new(status_line)
            .block(Block::default().borders(Borders::ALL));

        frame.render_widget(paragraph, area);
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}
