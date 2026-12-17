//! One linear export flow: Photos, Format, Export.
//!
//! Owns the step and the guards between steps. The exporters, choices and
//! plan stay where they are; this is the shell's state, not a second exporter.

/// The three steps, in order. Destination, review and export share one final
/// step; batch selection sits in Photos.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    #[default]
    Photos,
    Format,
    Export,
}

impl Step {
    pub const ALL: [Step; 3] = [Step::Photos, Step::Format, Step::Export];

    pub fn title(self) -> &'static str {
        match self {
            Step::Photos => "Photos",
            Step::Format => "Format",
            Step::Export => "Export",
        }
    }

    /// One line under the heading: what this step is for.
    pub fn hint(self) -> &'static str {
        match self {
            Step::Photos => "Choose photos and set their export order.",
            Step::Format => "Choose format, size and crop.",
            Step::Export => "Check the folder and file names, then export.",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|step| *step == self).unwrap_or(0)
    }

    pub fn next(self) -> Option<Step> {
        Self::ALL.get(self.index() + 1).copied()
    }

    pub fn previous(self) -> Option<Step> {
        self.index().checked_sub(1).and_then(|index| Self::ALL.get(index).copied())
    }
}

/// Whether a step can be left, and why not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Advance {
    Ready,
    Needs(String),
}

/// The flow's state: where it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flow {
    step: Step,
}

impl Flow {
    pub fn new() -> Flow {
        Flow::default()
    }

    pub fn step(&self) -> Step {
        self.step
    }

    /// An earlier step opens again; a later one waits for Continue.
    pub fn go_to(&mut self, step: Step) {
        if step <= self.step {
            self.step = step;
        }
    }

    pub fn back(&mut self) -> bool {
        match self.step.previous() {
            Some(step) => {
                self.step = step;
                true
            }
            None => false,
        }
    }

    /// The reason Continue is off, or Ready. `photos` is the set's count.
    pub fn can_advance(&self, photos: usize) -> Advance {
        match self.step {
            Step::Photos if photos == 0 => Advance::Needs("Add at least one photograph.".into()),
            _ => Advance::Ready,
        }
    }

    /// Moves on when the step is complete; otherwise says what is missing.
    pub fn advance(&mut self, photos: usize) -> Advance {
        let verdict = self.can_advance(photos);
        if verdict == Advance::Ready
            && let Some(next) = self.step.next()
        {
            self.step = next;
        }
        verdict
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_run_in_one_order() {
        assert_eq!(Step::ALL.map(Step::title), ["Photos", "Format", "Export"]);
        assert_eq!(Step::Photos.next(), Some(Step::Format));
        assert_eq!(Step::Export.next(), None);
        assert_eq!(Step::Photos.previous(), None);
        assert_eq!(Step::Export.previous(), Some(Step::Format));
    }

    #[test]
    fn an_empty_set_cannot_leave_photos() {
        let mut flow = Flow::default();
        assert_eq!(flow.advance(0), Advance::Needs("Add at least one photograph.".into()));
        assert_eq!(flow.step(), Step::Photos);
        assert_eq!(flow.advance(1), Advance::Ready);
        assert_eq!(flow.step(), Step::Format);
    }

    #[test]
    fn back_and_go_to_keep_the_step() {
        let mut flow = Flow::new();
        flow.advance(3);
        assert_eq!(flow.step(), Step::Format);
        assert!(flow.back());
        assert_eq!(flow.step(), Step::Photos);
        flow.advance(3);
        flow.go_to(Step::Photos);
        assert_eq!(flow.step(), Step::Photos);
        // A later step waits for Continue.
        flow.go_to(Step::Export);
        assert_eq!(flow.step(), Step::Photos);
    }

    #[test]
    fn the_last_step_has_no_next() {
        let mut flow = Flow::default();
        for _ in 0..2 {
            flow.advance(1);
        }
        assert_eq!(flow.step(), Step::Export);
        assert_eq!(flow.advance(1), Advance::Ready);
        assert_eq!(flow.step(), Step::Export);
    }
}
