//! wgpu draws every frame the kit captures of the suites of the stand as Metal drew it: each
//! case of each suite under both color schemes is drawn by the kit, captured and replayed, and
//! the replay is held against the Metal frame under the thresholds of the stand. A case the
//! stand would skip, and a frame the target refuses to capture, is listed as skipped with its
//! reason. The verdict against the Chrome etalon is printed beside the Metal one, not gated.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use morok_platform::{CapturedFrame, CapturedPipeline};
use morok_teststand::{
    COLOR_SCHEMES, ChromeBuild, CompiledSuite, EtalonStore, MorokSide, Rendering, Stand, Thresholds, compare,
    diff_image, suites,
};
use morok_wgpu_probe::Replayer;

fn main() -> ExitCode {
    let stand = Stand::of_workspace();
    let thresholds = Thresholds::read(&stand.thresholds_file).expect("the stand reads its thresholds");
    let chrome_build = ChromeBuild::read(&stand.chrome_build_file).expect("the stand reads its Chrome build");
    let store = EtalonStore::new(&stand.etalons_directory);
    let diffs_directory = workspace_root().join(DIFFS_DIRECTORY);
    if diffs_directory.exists() {
        fs::remove_dir_all(&diffs_directory).expect("the diff images of an earlier run are dropped");
    }
    let mut morok = MorokSide::new().expect("the kit opens its renderer");
    let mut replayer = Replayer::new().expect("wgpu opens a Metal device");

    let mut failures = Vec::new();
    let mut any_frame_draws_rects = false;
    let mut any_frame_draws_glyphs = false;
    for name in suites::NAMES {
        let suite = suites::named(name).expect("every name of the stand names a suite");
        let compiled = CompiledSuite::compile(&suite).expect("a suite of the stand compiles");
        let mut parity = SuiteParity::new(name, &thresholds, diffs_directory.join(name));
        for case in &suite.cases {
            let Some(etalon) = store.read(suite.name, case.name).expect("the etalon store reads") else {
                parity.skip_case(case.name, "no etalon");
                continue;
            };
            let changed = etalon.manifest.changed_inputs(&compiled.manifest(case, &chrome_build));
            if !changed.is_empty() {
                parity.skip_case(case.name, &format!("stale etalon ({})", changed.join(", ")));
                continue;
            }
            let captured = morok.render_case_captured(&compiled, case);
            for color_scheme in COLOR_SCHEMES {
                let frame_name = format!("{}-{color_scheme}", case.name);
                match captured.capture_under(color_scheme) {
                    Ok(frame) => {
                        let metal = captured.rendering.under(color_scheme);
                        let wgpu = Rendering {
                            image: replayer.replay(frame),
                            boxes: metal.boxes.clone(),
                        };
                        parity.hold(&frame_name, frame, metal, &wgpu, etalon.rendering.under(color_scheme));
                    }
                    Err(reason) => parity.skip(&frame_name, &reason.to_string()),
                }
            }
        }
        parity.print();
        any_frame_draws_rects |= parity.draws_rects;
        any_frame_draws_glyphs |= parity.draws_glyphs;
        failures.extend(parity.mismatches);
    }

    if !any_frame_draws_rects {
        failures.push("no replayed frame draws rectangles".to_owned());
    }
    if !any_frame_draws_glyphs {
        failures.push("no replayed frame draws glyphs".to_owned());
    }
    if failures.is_empty() {
        println!("replay_parity: every replayed frame matches the Metal frame");
        ExitCode::SUCCESS
    } else {
        for failure in &failures {
            eprintln!("replay_parity: {failure}");
        }
        ExitCode::FAILURE
    }
}

/// The replays of one suite: the frames replayed and skipped, the frames whose verdict against
/// Chrome differs between the renderers, and the frames wgpu drew otherwise than Metal, each
/// with a diff image in the directory of the suite.
struct SuiteParity<'a> {
    suite: &'static str,
    thresholds: &'a Thresholds,
    diffs_directory: PathBuf,
    replayed: usize,
    skipped: Vec<String>,
    chrome_verdicts_differ: Vec<String>,
    mismatches: Vec<String>,
    draws_rects: bool,
    draws_glyphs: bool,
}

impl<'a> SuiteParity<'a> {
    fn new(suite: &'static str, thresholds: &'a Thresholds, diffs_directory: PathBuf) -> Self {
        Self {
            suite,
            thresholds,
            diffs_directory,
            replayed: 0,
            skipped: Vec::new(),
            chrome_verdicts_differ: Vec::new(),
            mismatches: Vec::new(),
            draws_rects: false,
            draws_glyphs: false,
        }
    }

    fn skip_case(&mut self, case: &str, reason: &str) {
        for color_scheme in COLOR_SCHEMES {
            self.skip(&format!("{case}-{color_scheme}"), reason);
        }
    }

    fn skip(&mut self, frame_name: &str, reason: &str) {
        self.skipped.push(format!("{frame_name}: {reason}"));
    }

    /// Holds the replay of the frame against the Metal rendering; the boxes of the Metal
    /// rendering stand for both, as the layout is the same.
    fn hold(
        &mut self,
        frame_name: &str,
        frame: &CapturedFrame,
        metal: &Rendering,
        wgpu: &Rendering,
        chrome: &Rendering,
    ) {
        self.replayed += 1;
        self.draws_rects |= draws(frame, |pipeline| pipeline == CapturedPipeline::Rects);
        self.draws_glyphs |= draws(frame, |pipeline| matches!(pipeline, CapturedPipeline::Glyphs { .. }));
        let against_metal = compare(metal, wgpu, self.thresholds);
        if !against_metal.matches() {
            fs::create_dir_all(&self.diffs_directory).expect("the directory of the diff images is made");
            let diff_path = self.diffs_directory.join(format!("{frame_name}.png"));
            diff_image::write(&diff_path, metal, wgpu, &against_metal).expect("the diff image is written");
            self.mismatches.push(format!(
                "{}/{frame_name} differs from the Metal frame: {:?} (diff {})",
                self.suite,
                against_metal.mismatches,
                diff_path.display()
            ));
        }
        let metal_matches_chrome = compare(chrome, metal, self.thresholds).matches();
        let wgpu_matches_chrome = compare(chrome, wgpu, self.thresholds).matches();
        if metal_matches_chrome != wgpu_matches_chrome {
            self.chrome_verdicts_differ.push(format!(
                "{frame_name}: Metal {}, wgpu {}",
                verdict(metal_matches_chrome),
                verdict(wgpu_matches_chrome)
            ));
        }
    }

    fn print(&self) {
        println!(
            "{}: replayed {}, skipped {}",
            self.suite,
            self.replayed,
            self.skipped.len()
        );
        for skipped in &self.skipped {
            println!("  skipped {skipped}");
        }
        for difference in &self.chrome_verdicts_differ {
            println!("  against Chrome {difference}");
        }
    }
}

/// Whether a batch of the frame draws instances through a pipeline the predicate takes.
fn draws(frame: &CapturedFrame, pipeline: impl Fn(CapturedPipeline) -> bool) -> bool {
    frame
        .batches
        .iter()
        .any(|batch| batch.instance_count > 0 && pipeline(batch.pipeline))
}

fn verdict(matches: bool) -> &'static str {
    if matches { "matches" } else { "mismatches" }
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the probe lives two levels below the workspace root")
        .to_path_buf()
}

const DIFFS_DIRECTORY: &str = "target/wgpu-probe";
