use crate::element_id::ElementId;
use crate::geometry::offset::Offset;
use crate::geometry::point::Point;
use crate::geometry::size::Size;
use crate::motion::spring_id::SpringId;
use crate::scroll::picked_row::PickedRow;
use crate::scroll::rubber_band::{shown_offset, unresisted_offset};
use crate::scroll::scroll_anchor::ScrollAnchor;
use crate::scroll::scroll_bars::ScrollBars;
use crate::scroll::scroll_phase::ScrollPhase;

/// What a tree keeps about an element of the `Scroll` role: how far its content is scrolled,
/// how far it can be, and the gesture and springs that move it.
#[derive(Debug, Default)]
pub(crate) struct ScrollState {
    /// Where the content is now: within the limits, or past them while a gesture pulls it there
    /// or a spring takes it back.
    pub(crate) offset: Offset,
    /// Where the gesture under way would put the content without the resistance of the edges.
    unresisted: Offset,
    /// The offset the last frame showed: what is painted and hit.
    pub(crate) shown: Offset,
    /// An offset asked for before the limits it is kept within were known; the next frame
    /// takes it.
    pub(crate) requested: Option<Offset>,
    /// The largest offset of each axis as the last layout found it: zero on an axis that does
    /// not scroll or whose content fits.
    pub(crate) limit: Offset,
    /// The size of the padding box, which the content scrolls in.
    pub(crate) viewport: Size,
    pub(crate) bars: Option<ScrollBars>,
    /// The springs taking an offset past a limit back to it, by axis: each moves the distance
    /// past the limit down to none.
    pub(crate) return_x: Option<SpringId>,
    pub(crate) return_y: Option<SpringId>,
    /// The offset the springs take the content back to.
    pub(crate) returns_to: Offset,
    /// Whether a gesture or its momentum is under way.
    pub(crate) is_in_gesture: bool,
    /// Whether the offset moved in the last frame, so that its scroll bars show.
    pub(crate) moved_in_last_frame: bool,
    pub(crate) anchor: Option<ScrollAnchor>,
    /// The row the anchor holds through the next layout, picked where the last frame left the
    /// content.
    pub(crate) picked_row: Option<PickedRow>,
    /// Whether the content stood at its end before the layout of this frame, to stand there
    /// after it.
    pub(crate) is_held_at_end: bool,
    /// An element whose top the next layout brings to the top of the viewport.
    pub(crate) element_goal: Option<ElementId>,
}

impl ScrollState {
    /// The offset nearest to `offset` within the limits.
    pub(crate) fn clamped(&self, offset: Offset) -> Offset {
        Offset {
            x: offset.x.clamp(0.0, self.limit.x),
            y: offset.y.clamp(0.0, self.limit.y),
        }
    }

    pub(crate) fn has_return(&self) -> bool {
        self.return_x.is_some() || self.return_y.is_some()
    }

    /// Moves the content to `offset` within the limits, ending what moved it before.
    pub(crate) fn move_to(&mut self, offset: Offset) {
        self.offset = self.clamped(offset);
        self.unresisted = self.offset;
    }

    /// Moves the content by a scroll of the phase: a scroll of no gesture stops at the limits,
    /// a gesture pulls the content past them against the resistance of the edge. The axes that
    /// do not scroll keep their offset.
    pub(crate) fn scroll(&mut self, delta: Point, phase: ScrollPhase, scrolls_x: bool, scrolls_y: bool) {
        let delta = Offset {
            x: if scrolls_x { f64::from(delta.x) } else { 0.0 },
            y: if scrolls_y { f64::from(delta.y) } else { 0.0 },
        };
        if !phase.is_of_gesture() {
            self.move_to(Offset {
                x: self.offset.x + delta.x,
                y: self.offset.y + delta.y,
            });
            return;
        }
        self.unresisted.x += delta.x;
        self.unresisted.y += delta.y;
        self.offset = Offset {
            x: shown_offset(self.unresisted.x, self.limit.x, f64::from(self.viewport.width)),
            y: shown_offset(self.unresisted.y, self.limit.y, f64::from(self.viewport.height)),
        };
    }

    /// Keeps what the content showed before a layout: its end, when it stood there, or else the
    /// row the anchor picked, by moving the content as far as layout moved that row. The point a
    /// gesture under way would reach moves with it, so that the gesture goes on from where the
    /// content is.
    pub(crate) fn hold_through_layout(&mut self, is_held_at_end: bool, anchor_shift: Option<f64>) {
        if is_held_at_end {
            self.move_to(Offset {
                x: self.offset.x,
                y: self.limit.y,
            });
        } else if let Some(shift) = anchor_shift {
            self.offset.y += shift;
            self.unresisted.y += shift;
        }
    }

    /// Takes the gesture back from where the content is now, past a limit or not: a spring
    /// that was taking it back has been stopped.
    pub(crate) fn resume_gesture(&mut self) {
        self.unresisted = Offset {
            x: unresisted_offset(self.offset.x, self.limit.x, f64::from(self.viewport.width)),
            y: unresisted_offset(self.offset.y, self.limit.y, f64::from(self.viewport.height)),
        };
    }
}
