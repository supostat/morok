use std::path::Path;
use std::ptr::{self, NonNull};

use morok_core::FontRequest;
use objc2_core_foundation::{CFError, CFRetained, CFURL};
use objc2_core_text::{CTFontManagerError, CTFontManagerRegisterFontsForURL, CTFontManagerScope};

use crate::text::font_error::FontError;
use crate::text::font_library::font_library;

/// Registers the fonts of a file — a font, or a collection of them — for this process: from
/// then on a style names them by their family, as it names a family of the system. A file
/// registered once registers again without an error. Text the windows laid out before keeps
/// the font it was set in, so an application registers its fonts before its first window.
pub fn register_font_file(path: impl AsRef<Path>) -> Result<(), FontError> {
    let path = path.as_ref();
    let url = CFURL::from_file_path(path).ok_or_else(|| FontError::Missing(path.to_owned()))?;
    let mut error: *mut CFError = ptr::null_mut();
    // SAFETY: the pointer is valid and receives the error of a failed registration.
    let registered = unsafe { CTFontManagerRegisterFontsForURL(&url, CTFontManagerScope::Process, &raw mut error) };
    if !registered {
        let error = NonNull::new(error).expect("a failed registration gives its error");
        // SAFETY: the error of a failed registration belongs to the caller.
        let error = unsafe { CFRetained::from_raw(error) };
        if let Some(refusal) = refusal(path, &error) {
            return Err(refusal);
        }
    }
    font_library().forget_resolved_requests();
    Ok(())
}

/// The family of the font a request resolves to, the font the shaper sets its text in: the
/// first of its families the process has, or the family of the system font. An application
/// sees by it whether a family it registered is found.
pub fn resolved_family(request: &FontRequest<'_>) -> String {
    let mut library = font_library();
    let font = library.resolve(request);
    // SAFETY: the font is valid.
    unsafe { library.font(font).family_name() }.to_string()
}

/// What a failed registration means for the application: a file registered before is no
/// failure.
fn refusal(path: &Path, error: &CFError) -> Option<FontError> {
    match CTFontManagerError(error.code()) {
        CTFontManagerError::AlreadyRegistered => None,
        CTFontManagerError::FileNotFound => Some(FontError::Missing(path.to_owned())),
        CTFontManagerError::UnrecognizedFormat | CTFontManagerError::InvalidFontData => {
            Some(FontError::NotAFont(path.to_owned()))
        }
        _ => Some(FontError::Refused {
            path: path.to_owned(),
            reason: error.description().map_or_else(
                || format!("error {}", error.code()),
                |description| description.to_string(),
            ),
        }),
    }
}
