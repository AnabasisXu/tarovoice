use std::path::PathBuf;

use qingyu_core::LocalQwenASRClient;
use qingyu_platform::{FocusSnapshot, TextInjector};
use tokio::{runtime::Runtime, sync::watch, task::JoinHandle};

pub struct XasrPreview {
    stream: JoinHandle<()>,
    frames: watch::Receiver<String>,
    focus: Option<FocusSnapshot>,
    sandbox_before: Option<String>,
    draft: String,
    stopped: bool,
}

// Older workers send only the last 96 Unicode scalars of each hypothesis.
fn expand(previous: &str, snapshot: &str) -> String {
    let mut chars = snapshot.chars();
    if chars.by_ref().count() != 96 || previous.is_empty() {
        return snapshot.to_owned();
    }
    let window: Vec<_> = previous.char_indices().rev().take(96).collect();
    let tail: Vec<_> = snapshot.chars().collect();
    for n in (4..=window.len()).rev() {
        for a in (n..=window.len()).rev() {
            if window[a - n..a]
                .iter()
                .rev()
                .map(|p| p.1)
                .eq(tail[..n].iter().copied())
            {
                return previous[..window[a - 1].0].to_owned() + snapshot;
            }
        }
    }
    previous.to_owned()
}

impl XasrPreview {
    pub fn start(
        rt: &Runtime,
        client: LocalQwenASRClient,
        path: PathBuf,
        focus: Option<FocusSnapshot>,
        sandbox_before: Option<String>,
    ) -> Self {
        let (tx, frames) = watch::channel(String::new());
        let stream = rt.spawn(async move { client.stream_xasr(&path, Some(tx)).await });
        Self {
            stream,
            frames,
            focus,
            sandbox_before,
            draft: String::new(),
            stopped: false,
        }
    }

    pub fn refresh(&mut self, sandbox: &mut String) {
        if self.stopped || !self.frames.has_changed().unwrap_or(false) {
            return;
        }
        let snapshot = self
            .frames
            .borrow_and_update()
            .replace(char::is_control, " ");
        let next = expand(&self.draft, &snapshot);
        if next == self.draft {
            return;
        }
        if let Some(before) = &self.sandbox_before {
            let expected = if self.draft.is_empty() {
                before
            } else {
                &self.draft
            };
            if sandbox != expected {
                self.stopped = true;
                return;
            }
            sandbox.clone_from(if next.is_empty() { before } else { &next });
        } else if !self
            .focus
            .as_ref()
            .is_some_and(|f| TextInjector::replace_draft(f, &self.draft, &next))
        {
            self.stopped = true;
            return;
        }
        self.draft = next;
    }

    pub fn freeze(&mut self) {
        self.stopped = true;
        self.stream.abort();
    }

    // Restore the original insertion point just before the ordinary final paste.
    pub fn withdraw(mut self, sandbox: &mut String) -> bool {
        self.freeze();
        if self.draft.is_empty() {
            return true;
        }
        if let Some(before) = self.sandbox_before.take() {
            if *sandbox == self.draft {
                *sandbox = before;
            }
            return true;
        }
        self.focus
            .as_ref()
            .is_some_and(|f| TextInjector::replace_draft(f, &self.draft, ""))
    }
}

impl Drop for XasrPreview {
    fn drop(&mut self) {
        self.stream.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rolling_worker_keeps_beginning() {
        let s: String = (0..140)
            .map(|i| char::from_u32(i + 0x4e00).unwrap())
            .collect();
        let mut draft = String::new();
        for n in (7usize..=140).step_by(7) {
            draft = expand(&draft, &s[3 * n.saturating_sub(96usize)..3 * n]);
        }
        assert_eq!(draft, s);
        assert_eq!(expand("时机", "实机测试"), "实机测试");
    }
}
