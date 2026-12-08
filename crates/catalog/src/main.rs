#![forbid(unsafe_code)]

use std::process::ExitCode;

use morok_catalog::{Catalog, FONT_FILE, Page};

fn main() -> ExitCode {
    if let Err(error) = morok::register_font(FONT_FILE) {
        eprintln!("morok-catalog: {error}");
        return ExitCode::FAILURE;
    }
    match Catalog::launch(Page::Buttons) {
        Ok(catalog) => {
            catalog.run();
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("morok-catalog: {error}");
            ExitCode::FAILURE
        }
    }
}
