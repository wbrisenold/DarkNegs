//! Wedding Pass: four steps from a folder to a delivered set, and the next
//! photograph in each. The counts come from the sidecars the library already
//! holds; nothing new is stored.

use negs_library::Item;

use super::Model;

/// The four steps, in the order a wedding takes them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PassStage {
    /// Each frame gets a rating or a flag.
    #[default]
    Cull,
    /// Each frame gets its own edits.
    Edit,
    /// The edited frames are written out.
    Export,
    /// The folder opens for the client.
    Deliver,
}

impl PassStage {
    pub const ALL: [PassStage; 4] = [
        PassStage::Cull,
        PassStage::Edit,
        PassStage::Export,
        PassStage::Deliver,
    ];

    pub fn title(self) -> &'static str {
        match self {
            PassStage::Cull => "Cull",
            PassStage::Edit => "Edit",
            PassStage::Export => "Export",
            PassStage::Deliver => "Deliver",
        }
    }

    /// The step's number, from one.
    pub fn number(self) -> usize {
        match self {
            PassStage::Cull => 1,
            PassStage::Edit => 2,
            PassStage::Export => 3,
            PassStage::Deliver => 4,
        }
    }

    pub fn next(self) -> Option<PassStage> {
        match self {
            PassStage::Cull => Some(PassStage::Edit),
            PassStage::Edit => Some(PassStage::Export),
            PassStage::Export => Some(PassStage::Deliver),
            PassStage::Deliver => None,
        }
    }

    /// The key words that do this step, for the bar's hint.
    pub fn hint(self) -> &'static str {
        match self {
            PassStage::Cull => "1–5 · P · X · arrows",
            PassStage::Edit => "sliders · V · Shift+V",
            PassStage::Export => "batch · resume",
            PassStage::Deliver => "folder",
        }
    }
}

/// How far the set is through each step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassProgress {
    pub total: usize,
    pub culled: usize,
    pub edited: usize,
}

impl PassProgress {
    /// The photographs the step is done with.
    pub fn done(self, stage: PassStage) -> usize {
        match stage {
            PassStage::Cull => self.culled,
            PassStage::Edit => self.edited,
            // Writing and delivering act on the set, not on a frame.
            PassStage::Export | PassStage::Deliver => self.total,
        }
    }

    pub fn complete(self, stage: PassStage) -> bool {
        self.total > 0 && self.done(stage) == self.total
    }
}

impl Model {
    /// The set's counts, over the photographs the strip shows (the catalog's
    /// filter included), read from the sidecars.
    pub fn pass_progress(&self) -> PassProgress {
        // The whole visible Library set, not only the open folder's strip.
        let items = self.shown_items();
        let Some(library) = &self.shelf.library else {
            return PassProgress::default();
        };
        let mut progress = PassProgress {
            total: items.len(),
            ..PassProgress::default()
        };
        for item in &items {
            let summary = library.summary(item);
            if summary.rating > 0 || summary.flag.is_some() {
                progress.culled += 1;
            }
            if summary.edited {
                progress.edited += 1;
            }
        }
        progress
    }

    /// The next photograph the step is not done with, after the open one and
    /// round the end. None when the step is complete.
    pub fn pass_next(&self, stage: PassStage) -> Option<Item> {
        if !matches!(stage, PassStage::Cull | PassStage::Edit) {
            return None;
        }
        let items = self.shown_items();
        let library = self.shelf.library.as_ref()?;
        if items.is_empty() {
            return None;
        }
        let done = |item: &Item| {
            let summary = library.summary(item);
            match stage {
                PassStage::Cull => summary.rating > 0 || summary.flag.is_some(),
                PassStage::Edit => summary.edited,
                _ => true,
            }
        };
        let start = self
            .library_item()
            .and_then(|current| items.iter().position(|item| *item == current))
            .unwrap_or(items.len() - 1);
        for offset in 1..=items.len() {
            let item = &items[(start + offset) % items.len()];
            if !done(item) {
                return Some(item.clone());
            }
        }
        None
    }

    /// What the Export step writes: every photograph the set has edits for.
    pub fn pass_export_items(&self) -> Vec<Item> {
        let items = self.shown_items();
        let Some(library) = &self.shelf.library else {
            return Vec::new();
        };
        items
            .into_iter()
            .filter(|item| library.summary(item).edited)
            .collect()
    }

    /// Keeps the open photograph's edits as a named look. A look of the same
    /// film and paper is replaced. The newest eight stay.
    pub fn save_pass_look(&mut self) -> Option<String> {
        self.source.as_ref()?;
        // Same name and same edits refreshes it; the same film and paper with
        // other edits is another look, named " (2)", " (3)".
        let state = self.state.clone();
        let base = format!("{} · {}", self.state.film, self.state.paper);
        let mut name = base.clone();
        let mut suffix = 2;
        while let Some(index) = self.prefs.looks.iter().position(|kept| kept.name == name) {
            if self.prefs.looks[index].state == state {
                self.prefs.looks[index] = crate::session::SavedLook {
                    name: name.clone(),
                    state,
                };
                self.prefs.save();
                return Some(name);
            }
            name = format!("{base} ({suffix})");
            suffix += 1;
        }
        self.prefs.looks.push(crate::session::SavedLook {
            name: name.clone(),
            state,
        });
        if self.prefs.looks.len() > 8 {
            self.prefs.looks.remove(0);
        }
        self.prefs.save();
        Some(name)
    }

    /// Pastes a kept look onto the strip's targets, the open photograph in
    /// place. True when the library took it.
    pub fn apply_pass_look(&mut self, index: usize) -> bool {
        let Some(look) = self.prefs.looks.get(index) else {
            return false;
        };
        let state = look.state.clone();
        self.apply_look_state(state)
    }
}
