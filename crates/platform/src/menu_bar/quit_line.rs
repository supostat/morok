use objc2::rc::Retained;
use objc2_app_kit::NSMenuItem;
use objc2_foundation::{NSProcessInfo, NSString};

/// The line of the menu of the application that quits it: the title the application named for
/// it, and the line of the bar shown now. The bar is built anew only when the menus of a window
/// change, so a title named later renames the line shown instead of waiting for the next bar.
pub(crate) struct QuitLine {
    named_title: Option<String>,
    shown: Option<Retained<NSMenuItem>>,
}

impl QuitLine {
    pub(crate) const fn new() -> Self {
        Self {
            named_title: None,
            shown: None,
        }
    }

    /// Titles `line` and takes it as the line of the bar shown now.
    pub(crate) fn show(&mut self, line: Retained<NSMenuItem>) {
        line.setTitle(&NSString::from_str(&self.title()));
        self.shown = Some(line);
    }

    /// Names the title of the line, and renames the line of the bar shown now.
    pub(crate) fn name(&mut self, title: &str) {
        self.named_title = Some(String::from(title));
        if let Some(line) = &self.shown {
            line.setTitle(&NSString::from_str(title));
        }
    }

    /// The title the application named, or "Quit" and the name of the process.
    fn title(&self) -> String {
        self.named_title
            .clone()
            .unwrap_or_else(|| format!("Quit {}", NSProcessInfo::processInfo().processName()))
    }
}
