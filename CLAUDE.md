# CLAUDE.md

This file provides guidance to Claude Code when working with this repository.

## Project Overview

**chz-talk-assistant** is a real-time talk script assistant for Chzzk (Korean streaming platform) streamers. It:
- Connects to Chzzk chat via WebSocket to receive real-time messages
- Captures the streamer's voice via microphone and converts it to text using Whisper STT
- Generates contextual talk scripts using Claude API based on chat activity and streamer speech
- Displays everything in a terminal UI built with ratatui

## Build Commands

```bash
# Build the project
cargo build

# Build with release optimizations
cargo build --release

# Run the application
cargo run

# Run with debug logging
RUST_LOG=chz_talk_assistant=debug cargo run

# Check code without building
cargo check

# Format code
cargo fmt

# Run linter
cargo clippy
```

## System Dependencies

The project requires these system packages for audio capture (alsa-sys):
- Fedora/RHEL: `alsa-lib-devel clang llvm-devel cmake`
- Ubuntu/Debian: `libasound2-dev clang llvm cmake`

Whisper model file is also required:
- Download from: https://huggingface.co/ggerganov/whisper.cpp/tree/main
- Default path: `models/ggml-medium.bin`

## Architecture

```
src/
├── main.rs           # Entry point, main event loop with tokio::select!
├── config.rs         # Configuration structs (TOML based)
├── event.rs          # Shared event types (ChatMessage, StreamerUtterance, etc.)
├── chzzk/
│   ├── mod.rs
│   ├── client.rs     # WebSocket client for Chzzk chat
│   └── types.rs      # Chzzk-specific message types
├── stt/
│   ├── mod.rs        # SttManager orchestrates audio capture + whisper
│   ├── audio_capture.rs  # cpal-based microphone input
│   └── whisper_engine.rs # whisper-rs wrapper
├── llm/
│   ├── mod.rs        # ScriptEngine manages context and generation
│   ├── prompt.rs     # PromptBuilder creates XML-structured prompts
│   └── anthropic.rs  # Anthropic API client
├── tui/
│   ├── mod.rs        # Terminal init/restore
│   ├── app.rs        # App state and rendering
│   └── widgets.rs    # Custom ratatui widgets
└── context/
    └── mod.rs        # ContextManager for timeline management
```

### Key Patterns

1. **Event-driven architecture**: Uses `tokio::sync::broadcast` channels to communicate between modules. All modules emit `AppEvent` variants.

2. **XML-structured prompts**: The LLM prompts use XML tags for structured context:
   - `<broadcast-context>` - streamer persona and target audience
   - `<timeline>` - chronological chat messages and streamer utterances
   - `<task>` - script generation instructions

3. **Configuration**: TOML-based config stored in `~/.config/chz-talk/assistant/config.toml`. Contains:
   - Target audience (gender, age, interests)
   - Streamer RP/persona
   - Chzzk channel ID
   - LLM API settings
   - STT model path

## Important Notes

- The Chzzk chat API is unofficial and may change. WebSocket endpoint: `wss://kr-ss1.chat.naver.com/chat`
- Audio is resampled to 16kHz mono for Whisper using linear interpolation
- STT processes 3-second audio buffers with 25% overlap
- The UI has 3 tabs: Main (chat + utterances), Scripts, Settings

## Keyboard Shortcuts

- `q` - Quit
- `1/2/3` - Switch tabs
- `Tab/Shift+Tab` - Cycle tabs
- `j/k` - Navigate script list
- `r` - Request script generation
