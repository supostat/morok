use morok_components::styles::{CLASSES, STYLE_SHEET};
use morok_components::tokens::{DARK, LIGHT};
use morok_components::{KIT_TOKENS, STYLESHEETS, StylesheetSource};
use morok_css::{CompiledTokens, SourceFile, compile_stylesheets, compile_tokens};
use morok_style::{Class, StyleSheet};

const TOKENS_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../design/system/tokens.css");

fn kit_tokens() -> CompiledTokens {
    compile_tokens(&SourceFile::read(TOKENS_FILE).expect("the tokens of the kit are readable"))
        .unwrap_or_else(|diagnostics| panic!("the tokens of the kit compile:\n{diagnostics}"))
}

fn kit_stylesheets() -> Vec<SourceFile> {
    STYLESHEETS
        .iter()
        .map(|StylesheetSource { path, text }| SourceFile::new(*path, *text))
        .collect()
}

fn host_stylesheet() -> SourceFile {
    SourceFile::new(
        "host.css",
        ".workbench { display: flex; } .workbench > .button { flex: none; }",
    )
}

fn compiled(stylesheets: &[SourceFile]) -> StyleSheet {
    compile_stylesheets(stylesheets, &kit_tokens())
        .unwrap_or_else(|diagnostics| panic!("the stylesheets compile:\n{diagnostics}"))
}

#[test]
fn the_listed_stylesheets_compile_to_the_tables_of_the_build() {
    let tokens = kit_tokens();

    let compiled = compile_stylesheets(&kit_stylesheets(), &tokens)
        .unwrap_or_else(|diagnostics| panic!("the stylesheets of the kit compile:\n{diagnostics}"));

    assert!(
        compiled == STYLE_SHEET,
        "`STYLESHEETS` lists every stylesheet under `src`, in the order of their paths"
    );
    assert!(tokens.light == LIGHT && tokens.dark == DARK);
}

#[test]
fn the_tokens_of_the_kit_are_shipped_as_the_build_compiled_them() {
    let tokens = compile_tokens(&SourceFile::new(KIT_TOKENS.path, KIT_TOKENS.text))
        .unwrap_or_else(|diagnostics| panic!("the tokens of the kit compile:\n{diagnostics}"));

    assert_eq!(KIT_TOKENS.path, "design/system/tokens.css");
    assert!(tokens.light == LIGHT && tokens.dark == DARK);
}

#[test]
fn the_style_sheet_of_the_kit_holds_every_class_of_the_kit_in_place() {
    assert_eq!(STYLE_SHEET.first_class_out_of_place(&STYLE_SHEET), None);
}

#[test]
fn a_host_that_compiles_its_stylesheets_after_those_of_the_kit_keeps_the_classes_of_the_kit() {
    let mut stylesheets = kit_stylesheets();
    stylesheets.push(host_stylesheet());

    let compiled = compiled(&stylesheets);

    assert_eq!(compiled.class_named("button"), Some(CLASSES.button));
    assert_eq!(compiled.class_named("primary"), Some(CLASSES.primary));
    assert_eq!(
        compiled.class_named("workbench").map(Class::index),
        Some(STYLE_SHEET.classes.len())
    );
    assert_eq!(compiled.first_class_out_of_place(&STYLE_SHEET), None);
}

#[test]
fn a_host_that_compiles_its_stylesheets_before_those_of_the_kit_moves_the_first_class_of_the_kit() {
    let mut stylesheets = vec![host_stylesheet()];
    stylesheets.extend(kit_stylesheets());

    let compiled = compiled(&stylesheets);

    assert_eq!(compiled.first_class_out_of_place(&STYLE_SHEET), Some(Class::new(0)));
    assert_ne!(compiled.class_named("button"), Some(CLASSES.button));
}

#[test]
fn a_style_sheet_without_the_last_stylesheet_of_the_kit_misses_the_first_class_past_its_end() {
    let stylesheets = kit_stylesheets();
    let compiled = compiled(&stylesheets[..stylesheets.len() - 1]);
    assert!(
        compiled.classes.len() < STYLE_SHEET.classes.len(),
        "the last stylesheet of the kit names a class no other one does"
    );

    let out_of_place = compiled.first_class_out_of_place(&STYLE_SHEET);

    assert_eq!(out_of_place.map(Class::index), Some(compiled.classes.len()));
}
