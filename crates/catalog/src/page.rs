use morok::components::view::Mount;
use morok::components::{KitIcon, ScrollView};
use morok::core::ElementId;

use crate::chart_view::ChartView;
use crate::disk_map::DiskMap;
use crate::file_manager::FileManager;
use crate::gallery::Gallery;
use crate::page_work::PageWork;
use crate::pages::{
    answer_page, buttons_page, collections_page, controls_page, devices_page, feed_page, icons_page, images_page,
    overlays_page, pickers_page, presence_page, rows_page, scaffolding_page, table_page, text_fields_page,
};
use crate::volume::Volume;

/// A page of the catalog: a family of the components of the kit, or a screen built of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Buttons,
    Icons,
    Images,
    TextFields,
    Controls,
    Collections,
    Rows,
    Table,
    Overlays,
    Pickers,
    Scaffolding,
    FileManager,
    DiskMap,
    Devices,
    Feed,
    Answer,
    Presence,
}

impl Page {
    /// The pages of the component families, in the order of the sidebar.
    pub const FAMILIES: [Self; 11] = [
        Self::Buttons,
        Self::Icons,
        Self::Images,
        Self::TextFields,
        Self::Controls,
        Self::Collections,
        Self::Rows,
        Self::Table,
        Self::Overlays,
        Self::Pickers,
        Self::Scaffolding,
    ];
    /// The screens built of the components.
    pub const SCREENS: [Self; 6] = [
        Self::FileManager,
        Self::DiskMap,
        Self::Devices,
        Self::Feed,
        Self::Answer,
        Self::Presence,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Buttons => "Buttons",
            Self::Icons => "Icons",
            Self::Images => "Images",
            Self::TextFields => "Text fields",
            Self::Controls => "Controls",
            Self::Collections => "Collections",
            Self::Rows => "Rows",
            Self::Table => "Table",
            Self::Overlays => "Overlays",
            Self::Pickers => "Select and combobox",
            Self::Scaffolding => "Window scaffolding",
            Self::FileManager => "File manager",
            Self::DiskMap => "Disk map",
            Self::Devices => "Devices",
            Self::Feed => "Feed",
            Self::Answer => "Answer",
            Self::Presence => "Presence",
        }
    }

    /// The components the page shows.
    pub fn components(self) -> &'static str {
        match self {
            Self::Buttons => "Button · IconButton",
            Self::Icons => "the icons of the kit",
            Self::Images => "Image · Video",
            Self::TextFields => "TextField · SearchField · TextArea",
            Self::Controls => "Checkbox · RadioGroup · Switch · Slider · SegmentedControl · ProgressBar · Spinner",
            Self::Collections => "List · Tree · Tabs",
            Self::Rows => "RowList with rows a thread reads and a clock",
            Self::Table => "Table",
            Self::Overlays => "Popover · Tooltip · Menu · ContextMenu · Dialog · Sheet · Toast",
            Self::Pickers => "Select · Combobox",
            Self::Scaffolding => "Toolbar · StatusBar · Sidebar · SplitView",
            Self::FileManager => "two tables in a split view",
            Self::DiskMap => "a sunburst on a canvas",
            Self::Devices => {
                "RowList with a RowMenu · Dialog with a dangerous answer · what the user sees of the window"
            }
            Self::Feed => "RowStack of threads beside a RowStack of messages an answer streams into",
            Self::Answer => "paragraphs of inline elements with links, a selection that copies, a paragraph that grows",
            Self::Presence => "Panel · StatusItem · DockPresence · a window under its title bar",
        }
    }

    pub fn icon(self) -> KitIcon {
        match self {
            Self::Buttons => KitIcon::Bolt,
            Self::Icons => KitIcon::Star,
            Self::Images => KitIcon::Image,
            Self::TextFields => KitIcon::Search,
            Self::Controls => KitIcon::Gear,
            Self::Collections => KitIcon::Grid,
            Self::Rows => KitIcon::File,
            Self::Table => KitIcon::Sort,
            Self::Overlays => KitIcon::Copy,
            Self::Pickers => KitIcon::Down,
            Self::Scaffolding => KitIcon::Sidebar,
            Self::FileManager => KitIcon::Folder,
            Self::DiskMap => KitIcon::Disk,
            Self::Devices => KitIcon::Home,
            Self::Feed => KitIcon::Mic,
            Self::Answer => KitIcon::Eye,
            Self::Presence => KitIcon::Flag,
        }
    }

    /// Builds the page, which shows the pictures of `gallery` and starts its work through
    /// `work`. A page of a family taller than the room it has scrolls inside it; the rows, the
    /// table and the screens fill that room.
    pub fn mount(self, mount: &mut Mount<'_>, gallery: &Gallery, work: &PageWork) -> ElementId {
        let scrolled = |build: fn(&mut Mount<'_>) -> ElementId, mount: &mut Mount<'_>| {
            ScrollView::new(build).label(self.title()).mount(mount)
        };
        match self {
            Self::Buttons => scrolled(buttons_page::mount, mount),
            Self::Icons => scrolled(icons_page::mount, mount),
            Self::Images => {
                let gallery = gallery.clone();
                ScrollView::new(move |mount| images_page::mount(mount, &gallery))
                    .label(self.title())
                    .mount(mount)
            }
            Self::TextFields => scrolled(text_fields_page::mount, mount),
            Self::Controls => scrolled(controls_page::mount, mount),
            Self::Collections => scrolled(collections_page::mount, mount),
            Self::Rows => rows_page::mount(mount, gallery, work),
            Self::Table => table_page::mount(mount),
            Self::Overlays => overlays_page::mount(mount),
            Self::Pickers => scrolled(pickers_page::mount, mount),
            Self::Scaffolding => scrolled(scaffolding_page::mount, mount),
            Self::FileManager => FileManager::mount(mount),
            Self::DiskMap => DiskMap::showing(Volume::Macintosh, ChartView::Sunburst).mount(mount),
            Self::Devices => devices_page::mount(mount, work),
            Self::Feed => feed_page::mount(mount, work),
            Self::Answer => answer_page::mount(mount, work),
            Self::Presence => {
                let work = work.clone();
                ScrollView::new(move |mount| presence_page::mount(mount, &work))
                    .label(self.title())
                    .mount(mount)
            }
        }
    }
}
