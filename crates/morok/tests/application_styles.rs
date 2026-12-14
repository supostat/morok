mod support;

use std::process::ExitCode;

use morok::components::styles::STYLE_SHEET;
use morok::components::{KIT_TOKENS, STYLESHEETS, StylesheetSource};
use morok::{Application, ApplicationError, Styles};
use morok_css::{SourceFile, compile_stylesheets, compile_tokens};

use support::Expectations;

fn main() -> ExitCode {
    let mut expectations = Expectations::default();

    a_style_sheet_that_moved_the_classes_of_the_kit_is_refused(&mut expectations);
    the_style_sheet_of_the_kit_is_accepted(&mut expectations);

    expectations.report("application styles")
}

fn a_style_sheet_that_moved_the_classes_of_the_kit_is_refused(expectations: &mut Expectations) {
    let styles = Styles {
        style_sheet: style_sheet_with_the_application_before_the_kit(),
        ..Styles::of_kit()
    };
    let first_class_of_the_kit = STYLE_SHEET.classes[0].name.to_string();

    let started = Application::new(styles);

    expectations.expect(
        matches!(&started, Err(ApplicationError::KitClassOutOfPlace(name)) if *name == first_class_of_the_kit),
        "a style sheet compiled with a stylesheet of the application before those of the kit is refused, \
         naming the first class of the kit",
        &outcome(&started),
    );
}

fn the_style_sheet_of_the_kit_is_accepted(expectations: &mut Expectations) {
    let started = Application::new(Styles::of_kit());

    expectations.expect(
        started.is_ok(),
        "the style sheet of the kit is accepted",
        &outcome(&started),
    );
}

fn style_sheet_with_the_application_before_the_kit() -> morok::style::StyleSheet {
    let tokens = compile_tokens(&source_file(&KIT_TOKENS))
        .unwrap_or_else(|diagnostics| panic!("the tokens of the kit compile:\n{diagnostics}"));
    let mut stylesheets = vec![SourceFile::new("application.css", ".workbench { display: flex; }")];
    stylesheets.extend(STYLESHEETS.iter().map(source_file));
    compile_stylesheets(&stylesheets, &tokens)
        .unwrap_or_else(|diagnostics| panic!("the stylesheets compile:\n{diagnostics}"))
}

fn source_file(source: &StylesheetSource) -> SourceFile {
    SourceFile::new(source.path, source.text)
}

fn outcome(started: &Result<Application, ApplicationError>) -> String {
    match started {
        Ok(_) => "the application started".to_string(),
        Err(error) => error.to_string(),
    }
}
