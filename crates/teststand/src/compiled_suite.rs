use morok_components::{KIT_TOKENS, STYLESHEETS, StylesheetSource};
use morok_css::{CompiledTokens, SourceFile, compile_application_tokens, compile_stylesheets, compile_tokens};
use morok_style::{ColorScheme, StyleSheet};

use crate::case::Case;
use crate::chrome_build::ChromeBuild;
use crate::harness_page;
use crate::manifest::Manifest;
use crate::marker_classes;
use crate::markup;
use crate::moment::Moment;
use crate::scene::Scene;
use crate::scroll_markup;
use crate::stand_error::StandError;
use crate::suite::Suite;

const STYLE_END_TAG: &str = "</style";

/// A suite whose stylesheets the compiler of the kit has accepted: both sides of the stand
/// render its cases from here.
#[derive(Debug)]
pub struct CompiledSuite<'a> {
    suite: &'a Suite,
    tokens: CompiledTokens,
    style_sheet: StyleSheet,
}

impl<'a> CompiledSuite<'a> {
    pub fn compile(suite: &'a Suite) -> Result<Self, StandError> {
        if let Some(unembeddable) = page_stylesheets(suite).find(|stylesheet| closes_style_element(stylesheet)) {
            return Err(StandError::Unembeddable {
                path: unembeddable.path().to_path_buf(),
            });
        }
        let kit_tokens =
            compile_tokens(&SourceFile::new(KIT_TOKENS.path, KIT_TOKENS.text)).map_err(StandError::Rejected)?;
        let tokens = compile_application_tokens(&kit_tokens, &suite.tokens).map_err(StandError::Rejected)?;
        let style_sheet = compile_stylesheets(&tree_stylesheets(suite), &tokens).map_err(StandError::Rejected)?;
        Ok(Self {
            suite,
            tokens,
            style_sheet,
        })
    }

    pub fn suite(&self) -> &'a Suite {
        self.suite
    }

    /// The tree of the case under the theme of the color scheme.
    pub(crate) fn scene(&self, case: &Case, color_scheme: ColorScheme) -> Scene {
        let theme = match color_scheme {
            ColorScheme::Light => self.tokens.light.clone(),
            ColorScheme::Dark => self.tokens.dark.clone(),
        };
        let mut scene = Scene::new(self.style_sheet.clone(), theme);
        (case.build)(&mut scene);
        scene.flush();
        scene
    }

    /// The page Chrome renders the case from. The tree of a case is the same under both
    /// themes, and so is its page: Chrome picks the tokens of a scheme itself.
    pub(crate) fn page(&self, case: &Case) -> String {
        let stylesheets: Vec<String> = page_stylesheets(self.suite)
            .map(|stylesheet| marker_classes::in_place_of_states(stylesheet.text()))
            .collect();
        harness_page::document(self.suite.tokens.text(), &stylesheets, &self.markup(case))
    }

    /// What an etalon of the case rendered now by `chrome_build` would be made of.
    pub fn manifest(&self, case: &Case, chrome_build: &ChromeBuild) -> Manifest {
        let stylesheets: Vec<&str> = page_stylesheets(self.suite).map(SourceFile::text).collect();
        Manifest::of(
            &stylesheets,
            &harness_page::document("", &[], &self.markup(case)),
            self.suite.tokens.text(),
            &chrome_build.version,
        )
    }

    /// The markup of the tree before any change, with what its edited texts and its static
    /// selection need, and the motion of the case for the page to play when it has one.
    fn markup(&self, case: &Case) -> String {
        let mut scene = self.scene(case, ColorScheme::Light);
        scene.resolve_styles();
        let mut markup = markup::of(&scene, &self.tokens);
        if let Some(support) = markup::edited_text_support(&scene) {
            markup.push_str(&support);
        }
        if let Some(support) = markup::static_selection_support(&scene) {
            markup.push_str(&support);
        }
        if let Some(support) = scroll_markup::scroll_support(&scene) {
            markup.push_str(&support);
        }
        if let Moment::InMotion { change, after } = case.moment {
            change(&mut scene);
            markup.push_str(&markup::motion_script(&scene, after));
        }
        markup
    }
}

/// The stylesheets Chrome is given for the cases of the suite, in the order of the cascade:
/// those of the components the cases mount, then those of the suite.
fn page_stylesheets(suite: &Suite) -> impl Iterator<Item = &SourceFile> {
    suite.component_stylesheets.iter().chain(&suite.stylesheets)
}

/// The stylesheets the tree of a case is styled by. A suite of components compiles every
/// stylesheet of the kit before its own, as an application does: only then have the classes of
/// the kit the IDs its components know them by. The rules of the components a case does not
/// mount match nothing in it.
fn tree_stylesheets(suite: &Suite) -> Vec<SourceFile> {
    if suite.component_stylesheets.is_empty() {
        return suite.stylesheets.clone();
    }
    STYLESHEETS
        .iter()
        .map(|StylesheetSource { path, text }| SourceFile::new(*path, *text))
        .chain(suite.stylesheets.iter().cloned())
        .collect()
}

/// Whether the text of the stylesheet would end the `style` element that embeds it.
fn closes_style_element(stylesheet: &SourceFile) -> bool {
    stylesheet.text().to_ascii_lowercase().contains(STYLE_END_TAG)
}
