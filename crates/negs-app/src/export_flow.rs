//! One linear export flow: Photos, Output, Format, Review, Export.
//!
//! Owns the step, the output choice and the guards between steps. The
//! exporters, choices and plan stay where they are; this is the shell's
//! state, not a second exporter.

/// The five steps, in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    #[default]
    Photos,
    Output,
    Format,
    Review,
    Export,
}

impl Step {
    pub const ALL: [Step; 5] = [Step::Photos, Step::Output, Step::Format, Step::Review, Step::Export];

    pub fn title(self) -> &'static str {
        match self {
            Step::Photos => "Photos",
            Step::Output => "Output",
            Step::Format => "Format",
            Step::Review => "Review",
            Step::Export => "Export",
        }
    }

    /// One line under the heading: what this step is for.
    pub fn hint(self) -> &'static str {
        match self {
            Step::Photos => "Check the set. Add, remove or reorder photographs.",
            Step::Output => "One file per photograph, or one ordered post.",
            Step::Format => "Choose size, file type and quality.",
            Step::Review => "Check the files, folder and names before export.",
            Step::Export => "One action writes the files.",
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

/// What the run writes: one file per photograph, or one ordered post.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Output {
    #[default]
    Separate,
    Carousel,
}

impl Output {
    pub const ALL: [Output; 2] = [Output::Separate, Output::Carousel];

    pub fn title(self) -> &'static str {
        match self {
            Output::Separate => "Separate photos",
            Output::Carousel => "Carousel",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Output::Separate => "Each photograph writes its own file, with its own edits and crop.",
            Output::Carousel => "The set writes as one ordered post, one slide per photograph.",
        }
    }
}

/// Whether a step can be left, and why not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Advance {
    Ready,
    Needs(String),
}

/// The flow's state: where it is and what it writes.
#[derive(Clone, Debug, PartialEq)]
pub struct Flow {
    step: Step,
    output: Output,
}

impl Default for Flow {
    fn default() -> Self {
        Flow { step: Step::Photos, output: Output::Separate }
    }
}

impl Flow {
    pub fn new(output: Output) -> Flow {
        Flow { step: Step::Photos, output }
    }

    pub fn step(&self) -> Step {
        self.step
    }

    pub fn output(&self) -> Output {
        self.output
    }

    /// Changing the output keeps the step, the set and its order.
    pub fn set_output(&mut self, output: Output) {
        self.output = output;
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
        assert_eq!(Step::ALL.map(Step::title), ["Photos", "Output", "Format", "Review", "Export"]);
        assert_eq!(Step::Photos.next(), Some(Step::Output));
        assert_eq!(Step::Export.next(), None);
        assert_eq!(Step::Photos.previous(), None);
        assert_eq!(Step::Review.previous(), Some(Step::Format));
    }

    #[test]
    fn an_empty_set_cannot_leave_photos() {
        let mut flow = Flow::default();
        assert_eq!(flow.advance(0), Advance::Needs("Add at least one photograph.".into()));
        assert_eq!(flow.step(), Step::Photos);
        assert_eq!(flow.advance(1), Advance::Ready);
        assert_eq!(flow.step(), Step::Output);
    }

    #[test]
    fn back_and_go_to_keep_the_output() {
        let mut flow = Flow::new(Output::Carousel);
        flow.advance(3);
        flow.advance(3);
        assert_eq!(flow.step(), Step::Format);
        assert!(flow.back());
        assert_eq!(flow.step(), Step::Output);
        assert_eq!(flow.output(), Output::Carousel);
        flow.go_to(Step::Photos);
        assert_eq!(flow.step(), Step::Photos);
        // A later step waits for Continue.
        flow.go_to(Step::Review);
        assert_eq!(flow.step(), Step::Photos);
    }

    #[test]
    fn changing_the_output_keeps_the_step() {
        let mut flow = Flow::default();
        flow.advance(2);
        flow.advance(2);
        flow.set_output(Output::Carousel);
        assert_eq!(flow.step(), Step::Format);
        assert_eq!(flow.output(), Output::Carousel);
    }

    #[test]
    fn the_last_step_has_no_next() {
        let mut flow = Flow::default();
        for _ in 0..4 {
            flow.advance(1);
        }
        assert_eq!(flow.step(), Step::Export);
        assert_eq!(flow.advance(1), Advance::Ready);
        assert_eq!(flow.step(), Step::Export);
    }
}
