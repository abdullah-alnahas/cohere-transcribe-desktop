//! cohere-transcribe-desktop — pick a video, transcribe locally with
//! Cohere Transcribe 2.0. See `codev/specs/1-video-transcription.md`.

pub mod childproc;
pub mod cli;
pub mod domain;
pub mod download;
pub mod ffmpeg;
pub mod mock;
pub mod progress;
pub mod render;
pub mod runner;
pub mod server;
pub mod store;
pub mod textshape;
