use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TilingParams {
    /// Gap between the area edge and windows.
    pub outer_gap: i32,
    /// Gap between adjacent windows.
    pub inner_gap: i32,
    /// Share of a new split given to the window that was split (left/top),
    /// 0.1..=0.9 (Hyprland's `default_split_ratio` halved).
    pub split_ratio: f32,
}

impl Default for TilingParams {
    fn default() -> Self {
        Self {
            outer_gap: 8,
            inner_gap: 8,
            split_ratio: super::dwindle::DEFAULT_SPLIT,
        }
    }
}
