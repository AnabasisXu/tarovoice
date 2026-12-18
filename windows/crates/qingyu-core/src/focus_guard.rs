use serde::{Deserialize, Serialize};

use crate::i18n::{ui_text, ui_text_fmt};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusTarget {
    pub pid: i32,
    #[serde(rename = "bundleID")]
    pub bundle_id: String,
    pub app_name: String,
}

impl FocusTarget {
    pub fn new(pid: i32, bundle_id: impl Into<String>, app_name: impl Into<String>) -> Self {
        Self {
            pid,
            bundle_id: bundle_id.into(),
            app_name: app_name.into(),
        }
    }

    pub fn matches(&self, other: Option<&FocusTarget>) -> bool {
        match other {
            Some(o) => self.pid > 0 && self.pid == o.pid && self.bundle_id == o.bundle_id,
            None => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InsertionDecision {
    /// Expected app is already frontmost; safe to paste immediately.
    InsertNow(FocusTarget),
    /// User clicked into QingYu's own editable HUD; reactivate expected target and verify before pasting.
    ReactivateTargetFirst(FocusTarget),
    /// User switched to a different app; ask for explicit confirmation to avoid inserting into the wrong app.
    ConfirmFocusSwitch {
        expected: FocusTarget,
        actual: FocusTarget,
    },
    /// Missing permission to synthesize input; copy to clipboard and inform user.
    CopyOnlyNoPermission,
    /// Expected target quit or cannot be identified; copy to clipboard safely.
    CopyOnlyTargetGone(String),
}

pub struct FocusGuard;

impl FocusGuard {
    pub fn evaluate(
        expected: Option<&FocusTarget>,
        frontmost: Option<&FocusTarget>,
        self_bundle_id: &str,
        is_target_alive: bool,
        has_accessibility: bool,
    ) -> InsertionDecision {
        if !has_accessibility {
            return InsertionDecision::CopyOnlyNoPermission;
        }
        let Some(expected) = expected else {
            return InsertionDecision::CopyOnlyTargetGone(ui_text("目标应用未知"));
        };
        if !is_target_alive {
            return InsertionDecision::CopyOnlyTargetGone(ui_text_fmt(
                "原目标应用「{0}」已退出",
                &[expected.app_name.as_str()],
            ));
        }
        let Some(frontmost) = frontmost else {
            return InsertionDecision::ReactivateTargetFirst(expected.clone());
        };
        if expected.matches(Some(frontmost)) {
            return InsertionDecision::InsertNow(expected.clone());
        }
        if !self_bundle_id.is_empty() && frontmost.bundle_id == self_bundle_id {
            return InsertionDecision::ReactivateTargetFirst(expected.clone());
        }
        InsertionDecision::ConfirmFocusSwitch {
            expected: expected.clone(),
            actual: frontmost.clone(),
        }
    }
}
