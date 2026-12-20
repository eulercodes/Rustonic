//! Loads audio files on a background thread so that the window never freezes.

use super::session::ClipView;
use super::waveform::{overview, OVERVIEW_BUCKETS};
use rustonic_audio::load_file;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

pub enum LoadResult {
    Loaded { path: PathBuf, clip: ClipView },
    Failed { path: PathBuf, message: String },
}

/// Loads run in parallel and finish in any order, but results are handed out in the order the
/// files were requested, so that dropping several files creates tracks in a predictable order.
pub struct Loader {
    sender: Sender<(u64, LoadResult)>,
    receiver: Receiver<(u64, LoadResult)>,
    next_sequence: u64,
    next_release: u64,
    finished: BTreeMap<u64, LoadResult>,
}

impl Loader {
    pub fn new() -> Self {
        let (sender, receiver) = channel();
        Self {
            sender,
            receiver,
            next_sequence: 0,
            next_release: 0,
            finished: BTreeMap::new(),
        }
    }

    /// How many files are still being loaded.
    pub fn pending(&self) -> usize {
        (self.next_sequence - self.next_release) as usize
    }

    /// Starts loading `path`. `wake` is called when the result is ready, so that the window can
    /// redraw (pass a closure that requests a repaint).
    pub fn request(
        &mut self,
        path: PathBuf,
        engine_rate: u32,
        wake: impl FnOnce() + Send + 'static,
    ) {
        let sequence = self.next_sequence;
        self.next_sequence += 1;
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let result = decode(&path, engine_rate);
            let _ = sender.send((sequence, result));
            wake();
        });
    }

    /// Returns the results that are ready, in request order. A result that finished early waits
    /// until the files requested before it have finished too.
    pub fn poll(&mut self) -> Vec<LoadResult> {
        for (sequence, result) in self.receiver.try_iter() {
            self.finished.insert(sequence, result);
        }
        let mut ready = Vec::new();
        while let Some(result) = self.finished.remove(&self.next_release) {
            ready.push(result);
            self.next_release += 1;
        }
        ready
    }
}

impl Default for Loader {
    fn default() -> Self {
        Self::new()
    }
}

/// Decodes a file and prepares it for the session. Runs on a loader thread.
pub fn decode(path: &Path, engine_rate: u32) -> LoadResult {
    match load_file(path) {
        Ok(source) => {
            let source = Arc::new(source);
            let engine_clip = if source.sample_rate() == engine_rate {
                Arc::clone(&source)
            } else {
                Arc::new(source.resampled(engine_rate))
            };
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("audio")
                .to_string();
            LoadResult::Loaded {
                path: path.to_path_buf(),
                clip: ClipView {
                    file_name,
                    overview: Arc::new(overview(&source, OVERVIEW_BUCKETS)),
                    duration_seconds: engine_clip.duration_seconds(),
                    source,
                    engine_clip,
                },
            }
        }
        Err(error) => LoadResult::Failed {
            path: path.to_path_buf(),
            message: error.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustonic_audio::write_wav;
    use rustonic_engine::AudioBuffer;
    use std::time::Duration;

    fn temp_wav(name: &str, rate: u32) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("rustonic-loader-{}-{name}", std::process::id()));
        write_wav(&path, &AudioBuffer::sine(rate, 440.0, 0.5, 0.5)).unwrap();
        path
    }

    #[test]
    fn decodes_and_converts_to_the_engine_rate() {
        let path = temp_wav("a.wav", 44_100);
        let result = decode(&path, 48_000);
        std::fs::remove_file(&path).ok();
        match result {
            LoadResult::Loaded { clip, .. } => {
                assert_eq!(clip.source.sample_rate(), 44_100);
                assert_eq!(clip.engine_clip.sample_rate(), 48_000);
                assert!((clip.duration_seconds - 0.5).abs() < 0.01);
                assert!(!clip.overview.is_empty());
                assert!(clip.file_name.ends_with("a.wav"));
            }
            LoadResult::Failed { message, .. } => panic!("failed: {message}"),
        }
    }

    #[test]
    fn a_bad_file_is_reported_not_a_panic() {
        match decode(Path::new("/no/such/file.wav"), 48_000) {
            LoadResult::Failed { message, .. } => assert!(message.contains("could not open")),
            LoadResult::Loaded { .. } => panic!("should not load"),
        }
    }

    fn failed(name: &str) -> LoadResult {
        LoadResult::Failed {
            path: PathBuf::from(name),
            message: String::new(),
        }
    }

    fn names(results: &[LoadResult]) -> Vec<String> {
        results
            .iter()
            .map(|r| match r {
                LoadResult::Failed { path, .. } | LoadResult::Loaded { path, .. } => {
                    path.display().to_string()
                }
            })
            .collect()
    }

    #[test]
    fn results_come_out_in_request_order_even_when_they_finish_out_of_order() {
        let mut loader = Loader::new();
        loader.next_sequence = 3; // three files requested
        let sender = loader.sender.clone();

        // The last file finishes first, then the middle one: nothing is released yet.
        sender.send((2, failed("third"))).unwrap();
        sender.send((1, failed("second"))).unwrap();
        assert!(loader.poll().is_empty());
        assert_eq!(loader.pending(), 3);

        // Once the first finishes, all three come out in order.
        sender.send((0, failed("first"))).unwrap();
        assert_eq!(names(&loader.poll()), ["first", "second", "third"]);
        assert_eq!(loader.pending(), 0);
    }

    #[test]
    fn background_loading_delivers_results_and_wakes_the_window() {
        let path = temp_wav("b.wav", 48_000);
        let (woken_tx, woken_rx) = channel();
        let mut loader = Loader::new();
        loader.request(path.clone(), 48_000, move || {
            let _ = woken_tx.send(());
        });
        assert_eq!(loader.pending(), 1);

        woken_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        let results = loader.poll();
        std::fs::remove_file(&path).ok();

        assert_eq!(results.len(), 1);
        assert!(matches!(results[0], LoadResult::Loaded { .. }));
        assert_eq!(loader.pending(), 0);
    }
}
