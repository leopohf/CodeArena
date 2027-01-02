//! Sizes of the exercise screen's panels, set by dragging their edges and
//! remembered between exercises in a file of their own.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub struct Split {
    key: &'static str,
    pub min: f32,
    /// What the editor keeps next to the panel.
    editor_min: f32,
    fallback: f32,
}

/// Height of the results and terminal panel under the editor.
pub static PANEL: Split = Split {
    key: "panelHeight",
    min: 120.,
    editor_min: 160.,
    fallback: 264.,
};

/// Width of the statement beside the editor.
pub static STATEMENT: Split = Split {
    key: "statementWidth",
    min: 280.,
    editor_min: 360.,
    fallback: 480.,
};

type Sizes = BTreeMap<String, f32>;

impl Split {
    /// The largest size, when `available` is shared by the editor and the panel.
    pub fn max(&self, available: f32) -> f32 {
        (available - self.editor_min).max(self.min)
    }

    pub fn clamp(&self, size: f32, available: f32) -> f32 {
        size.min(available - self.editor_min).max(self.min).round()
    }

    pub fn load(&self, file: &Path) -> f32 {
        let size = read(file).get(self.key).copied();
        size.filter(|size| *size >= self.min)
            .unwrap_or(self.fallback)
    }

    /// If it cannot be written, the next exercise starts at the default size.
    pub fn save(&self, file: &Path, size: f32) {
        let mut sizes = read(file);
        sizes.insert(self.key.into(), size);
        if let (Ok(text), Some(folder)) = (serde_json::to_string(&sizes), file.parent()) {
            _ = fs::create_dir_all(folder);
            _ = fs::write(file, text);
        }
    }
}

fn read(file: &Path) -> Sizes {
    let text = fs::read(file).unwrap_or_default();
    serde_json::from_slice(&text).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_size_that_fits() {
        assert_eq!(PANEL.clamp(300., 800.), 300.);
    }

    #[test]
    fn never_below_the_minimum() {
        assert_eq!(PANEL.clamp(20., 800.), PANEL.min);
    }

    #[test]
    fn leaves_room_for_the_editor() {
        // The editor keeps at least 160 px of the 600 available.
        assert_eq!(PANEL.clamp(590., 600.), 440.);
        // And 360 px of the width next to the statement.
        assert_eq!(STATEMENT.clamp(900., 1000.), 640.);
    }

    #[test]
    fn minimum_wins_in_a_tiny_window() {
        assert_eq!(PANEL.clamp(300., 200.), PANEL.min);
    }

    #[test]
    fn rounds_to_whole_pixels() {
        assert_eq!(PANEL.clamp(250.6, 800.), 251.);
    }

    #[test]
    fn defaults_when_nothing_is_stored() {
        let missing = Path::new("/nonexistent/ui.json");
        assert_eq!(PANEL.load(missing), PANEL.fallback);
        assert_eq!(STATEMENT.load(missing), STATEMENT.fallback);
    }

    #[test]
    fn round_trips() {
        let dir = tempfile::tempdir().unwrap();
        // The data folder does not exist until something is saved.
        let file = dir.path().join("data/ui.json");
        PANEL.save(&file, 340.);
        STATEMENT.save(&file, 520.);
        assert_eq!(PANEL.load(&file), 340.);
        assert_eq!(STATEMENT.load(&file), 520.);
    }

    #[test]
    fn defaults_on_garbage() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("ui.json");
        for text in ["abc", r#"{"panelHeight":"abc"}"#, r#"{"panelHeight":-5}"#] {
            fs::write(&file, text).unwrap();
            assert_eq!(PANEL.load(&file), PANEL.fallback, "{text}");
        }
    }
}
