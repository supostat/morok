use std::mem;

use crate::text::text_run::TextRun;

/// The runs of a paragraph, kept between two collections so that the buffer keeps its capacity.
/// A run borrows the font families of a theme, so the buffer is lent out for one collection at a
/// time and taken back empty.
#[derive(Debug, Default)]
pub(crate) struct RunBuffer(Vec<TextRun<'static>>);

impl RunBuffer {
    pub(crate) fn lend<'a>(&mut self) -> Vec<TextRun<'a>> {
        mem::take(&mut self.0)
    }

    /// The runs are dropped; the buffer that held them is kept. A run of one theme and of
    /// another lie alike in memory, so the buffer is collected in place.
    pub(crate) fn take_back(&mut self, mut runs: Vec<TextRun<'_>>) {
        runs.clear();
        self.0 = runs
            .into_iter()
            .map(|_| unreachable!("the runs were cleared"))
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use morok_style::{FontStyle, FontVariantNumeric, FontWeight};

    use super::RunBuffer;
    use crate::text::font_request::FontRequest;
    use crate::text::text_run::TextRun;

    #[test]
    fn a_buffer_taken_back_keeps_its_capacity() {
        let families = vec![Cow::Borrowed("system-ui")];
        let font = FontRequest {
            families: &families,
            size: 16.0,
            weight: FontWeight(400),
            style: FontStyle::Normal,
            numeric: FontVariantNumeric::Normal,
        };
        let mut buffer = RunBuffer::default();
        let mut runs = buffer.lend();
        runs.extend((0..32).map(|_| TextRun::covering("run", font, 0.0)));
        let capacity = runs.capacity();

        buffer.take_back(runs);
        let lent_again = buffer.lend();

        assert!(lent_again.is_empty());
        assert_eq!(lent_again.capacity(), capacity);
    }
}
