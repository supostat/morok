//! The catalog of the morok UI kit: an application that shows every family of the components
//! of the kit on a page of its own, in both color schemes and under two sets of token values,
//! and six screens of real applications built from them — a two-pane file manager, a disk
//! map that draws a sunburst on a canvas, the devices of an account with a menu of commands for
//! each, the feed of a chat an answer streams into beside its threads, a chat answer of
//! paragraphs, links, code, a quote, a list and a table that may be selected and copied, and
//! the presence of the application on the Mac: panels over the windows of every application,
//! the menu bar alone with a status item, and a window under its title bar. It is
//! built on the published crates of the kit alone, with stylesheets and tokens of its own
//! compiled by its build script.

#![forbid(unsafe_code)]

mod catalog;
mod catalog_window;
mod chart_view;
mod disk_map;
mod disk_map_chart;
mod disk_map_painter;
pub mod ember;
mod file_column;
mod file_entry;
mod file_manager;
mod file_pane;
mod file_place;
mod folder_usage;
mod gallery;
mod gallery_picture;
mod gradient_clip;
mod gradient_source;
mod page;
mod page_layout;
mod page_work;
mod pages;
mod pane_side;
mod picked_folder;
mod presence;
pub mod styles;
mod stylesheets;
mod sunburst;
mod sunburst_sector;
mod swatch;
mod thread_stop;
mod token_set;
pub mod tokens;
mod treemap;
mod treemap_tile;
mod visibility_change;
mod volume;

pub use catalog::{Catalog, FONT_FILE, WINDOW_MIN_SIZE, WINDOW_SIZE, WINDOW_TITLE, styles};
pub use catalog_window::NEW_WINDOW;
pub use chart_view::{CHART_SIZE, ChartView};
pub use disk_map::DiskMap;
pub use disk_map_painter::DiskMapPainter;
pub use file_manager::FileManager;
pub use folder_usage::FolderUsage;
pub use gallery::Gallery;
pub use gallery_picture::GalleryPicture;
pub use gradient_source::GradientSource;
pub use page::Page;
pub use page_work::PageWork;
pub use pages::answer_page::{STREAMED_ANSWER, streamed_words};
pub use pages::collections_page::LIST_ROWS;
pub use pages::feed_page::{ASKED_MESSAGE, MESSAGES, THREADS};
pub use pages::rows_page::TRACKS;
pub use pages::table_page::TABLE_ROWS;
pub use picked_folder::PickedFolder;
pub use presence::{ITEM_PANEL_SIZE, SEARCH_PANEL_SIZE, UNDER_TITLE_WINDOW_TITLE};
pub use stylesheets::{EMBER_TOKENS_STYLESHEET, STYLESHEETS, TOKENS_STYLESHEET};
pub use sunburst::Sunburst;
pub use sunburst_sector::SunburstSector;
pub use swatch::swatch_pixels;
pub use token_set::TokenSet;
pub use treemap::Treemap;
pub use treemap_tile::TreemapTile;
pub use volume::Volume;
