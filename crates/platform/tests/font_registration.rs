use std::borrow::Cow;
use std::path::{Path, PathBuf};

use morok_core::{FontRequest, TextRequest, TextRun, TextShaper, WidthConstraint};
use morok_platform::{CoreTextShaper, FontError, register_font_file, resolved_family};
use morok_style::{FontStyle, FontVariantNumeric, FontWeight, OverflowWrap};

const FAMILY: &str = "Golos Text";
static GOLOS_TEXT: [Cow<'static, str>; 1] = [Cow::Borrowed(FAMILY)];

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/fonts")
        .join(name)
}

fn golos_text(weight: u16) -> FontRequest<'static> {
    FontRequest {
        families: &GOLOS_TEXT,
        size: 16.0,
        weight: FontWeight(weight),
        style: FontStyle::Normal,
        numeric: FontVariantNumeric::Normal,
    }
}

fn width_of(font: FontRequest<'_>) -> f32 {
    let text = "Golos Text sets every weight";
    let runs = [TextRun::covering(text, font, 0.0)];
    let request = TextRequest {
        text,
        runs: &runs,
        overflow_wrap: OverflowWrap::Normal,
        width: WidthConstraint::MaxContent,
    };
    CoreTextShaper::new().measure(&request, &mut Vec::new()).width
}

fn names(error: &FontError, path: &Path) -> bool {
    error.to_string().contains(&path.display().to_string())
}

/// A registration holds for the whole process, so one test walks from before it to after it;
/// the tests of refusals register nothing.
#[test]
fn a_registered_font_file_is_found_by_its_family_with_its_weights() {
    let unregistered = resolved_family(&golos_text(400));
    assert_ne!(
        unregistered, FAMILY,
        "the system has no family {FAMILY} before the application registers it"
    );

    register_font_file(fixture("GolosText-Variable.ttf")).expect("the font file registers");

    assert_eq!(resolved_family(&golos_text(400)), FAMILY);
    assert_eq!(resolved_family(&golos_text(600)), FAMILY);
    let regular = width_of(golos_text(400));
    let semibold = width_of(golos_text(600));
    assert!(
        semibold > regular,
        "the semibold face sets wider text than the regular one: {semibold} against {regular}"
    );
    assert_eq!(
        register_font_file(fixture("GolosText-Variable.ttf")),
        Ok(()),
        "a file registered once registers again"
    );
}

#[test]
fn a_path_nothing_lies_at_is_an_error_naming_it() {
    let missing = fixture("Missing.ttf");

    let error = register_font_file(&missing).expect_err("nothing lies at the path");

    assert_eq!(error, FontError::Missing(missing.clone()));
    assert!(names(&error, &missing), "{error}");
}

#[test]
fn a_file_that_is_no_font_is_an_error_naming_it() {
    let license = fixture("OFL.txt");

    let error = register_font_file(&license).expect_err("a license is no font");

    assert_eq!(error, FontError::NotAFont(license.clone()));
    assert!(names(&error, &license), "{error}");
}
