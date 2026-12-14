/// The first and the last line a run of a paragraph has glyphs on, by their numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RunLines {
    pub(crate) first: usize,
    pub(crate) last: usize,
}

impl RunLines {
    /// Before the lines are read: no line yet.
    pub(crate) const NONE: Self = Self {
        first: usize::MAX,
        last: 0,
    };

    pub(crate) fn include(&mut self, line: usize) {
        self.first = self.first.min(line);
        self.last = self.last.max(line);
    }
}
