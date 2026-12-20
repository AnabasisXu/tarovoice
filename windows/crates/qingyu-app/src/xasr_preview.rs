use std::path::PathBuf;
use std::time::{Duration, Instant};

use qingyu_core::LocalQwenASRClient;
use qingyu_platform::{
    inline_preview::{Anchor, Overlay},
    FocusSnapshot, TextInjector,
};
use tokio::{runtime::Runtime, sync::watch, task::JoinHandle};

// Each recording owns its channels. No pending UIA lookup or network packet
// from a stopped session can update the next one.
pub struct XasrPreview {
    stream: JoinHandle<()>,
    tracking: JoinHandle<()>,
    target: Option<usize>,
    frames: watch::Receiver<(Instant, Anchor, String)>,
    overlay: Option<Overlay>,
}

impl XasrPreview {
    pub fn start(
        rt: &Runtime,
        client: LocalQwenASRClient,
        path: PathBuf,
        focus: Option<FocusSnapshot>,
    ) -> Self {
        let target = focus.as_ref().map(|snap| snap.hwnd);
        let (tx, mut rx) = watch::channel(String::new());
        let (output, frames) = watch::channel((Instant::now(), Anchor::Hidden, String::new()));
        let stream = rt.spawn(async move { client.stream_xasr(&path, Some(tx)).await });
        let tracking = rt.spawn(async move {
            while rx.changed().await.is_ok() {
                loop {
                    let text = rx.borrow_and_update().clone();
                    let start = Instant::now();
                    let anchor = match &focus {
                        _ if text.is_empty() => Anchor::Hidden,
                        None => Anchor::Fallback,
                        Some(snap) => {
                            let snap = snap.clone();
                            tokio::task::spawn_blocking(move || TextInjector::preview_anchor(&snap))
                                .await
                                .unwrap_or(Anchor::Hidden)
                        }
                    };
                    if output.send((start, anchor, text)).is_err() {
                        return;
                    }
                    if focus.is_none() || rx.borrow().is_empty() {
                        break;
                    }
                    tokio::select! {
                        changed = rx.changed() => if changed.is_err() { return; },
                        _ = tokio::time::sleep(Duration::from_millis(160)) => {}
                    }
                }
            }
        });
        Self {
            stream,
            tracking,
            target,
            frames,
            overlay: None,
        }
    }

    pub fn refresh(&mut self, fallback: &mut String) {
        let (at, anchor, text) = &*self.frames.borrow();
        let mut place = *anchor;
        if self.stream.is_finished()
            || self.target.is_some_and(|hwnd| {
                TextInjector::foreground_hwnd() != Some(hwnd)
                    || at.elapsed() > Duration::from_millis(500)
            })
        {
            place = Anchor::Hidden;
        }
        if matches!(place, Anchor::Caret { .. }) {
            if self.overlay.is_none() {
                self.overlay = Overlay::new();
            }
            if self
                .overlay
                .as_mut()
                .is_some_and(|panel| panel.show(place, text))
            {
                fallback.clear();
                return;
            }
            place = Anchor::Fallback;
        }
        self.overlay = None;
        if place == Anchor::Fallback {
            if text != fallback {
                fallback.clone_from(text);
            }
        } else {
            fallback.clear();
        }
    }
}

impl Drop for XasrPreview {
    fn drop(&mut self) {
        self.stream.abort();
        self.tracking.abort();
    }
}
