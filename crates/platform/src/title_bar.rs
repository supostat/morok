/// Where the title bar of a window lies against its surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleBar {
    /// Above the surface, with the title of the window in it.
    Standard,
    /// Over the top of the surface, transparent and without the title: the surface takes the
    /// whole window and draws under the title bar, where the buttons of the window stay.
    UnderContent,
}
