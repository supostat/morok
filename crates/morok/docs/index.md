# The index

Every name the facade, the components and the view export: what it is for, where the catalog
shows it and where it is declared. A dash stands where the catalog does not use the name. The
doc comment at the source says the rest.

## The facade: `morok`

Beside the names of the table the crate holds the module `guide`: this guide.

| Name | What it is for | In the catalog | Source |
|---|---|---|---|
| `Application` | The running application: opens windows, holds the signal graph, runs the event loop. | `crates/catalog/src/catalog.rs` | `crates/morok/src/application.rs` |
| `Window` | A window on screen for as long as the value lives. | `crates/catalog/src/catalog.rs` | `crates/morok/src/window.rs` |
| `Styles` | The style tables an application is built with: its style sheet and the values of its tokens under each color scheme. | `crates/catalog/src/catalog.rs` | `crates/morok/src/styles.rs` |
| `Runtime` | The signal graph of an application: `morok::reactive::Runtime` whose effects act on the surfaces. | — | `crates/morok/src/lib.rs` |
| `WindowOptions` | How a window opens: its title, the size of its content, whether it blurs what is behind it, where its title bar lies. | `crates/catalog/src/catalog.rs` | `crates/platform/src/window_options.rs` |
| `WindowVisibility` | What the user sees of an open window: shown, minimised into the Dock, or hidden with the application. | — | `crates/platform/src/window_visibility.rs` |
| `TitleBar` | Where the title bar of a window lies: above the surface, or over its top with the surface under it. | `crates/catalog/src/presence.rs` | `crates/platform/src/title_bar.rs` |
| `Panel` | A window without a frame over the windows of every application, at a point of the desktop, on screen for as long as the value lives; it takes the keyboard without making the application active. | `crates/catalog/src/presence.rs` | `crates/morok/src/panel.rs` |
| `PanelOptions` | How a panel opens: the size of its surface, its top left corner on the desktop, its level and its desktops. | — | `crates/platform/src/panel_options.rs` |
| `PanelLevel` | How high a panel stands: over the windows of every application, or over floating panels too. | — | `crates/platform/src/panel_level.rs` |
| `PanelSpaces` | Whether a panel shows on every desktop or on the one it opened on. | — | `crates/platform/src/panel_spaces.rs` |
| `StatusItem` | An item of the application in the menu bar of the system: a template icon, a title beside it, and a handler or a menu of the system for the click; it tells where it lies, so that a panel opens under it. | `crates/catalog/src/presence.rs` | `crates/platform/src/status_item.rs` |
| `DockPresence` | Where the application shows itself: in the Dock with a menu bar of its own, or in the menu bar of the system alone, its windows open either way. | `crates/catalog/src/presence.rs` | `crates/platform/src/dock_presence.rs` |
| `Display` | A display of the Mac as `Application::displays` finds it: its frame and visible part on the desktop, its scale, whether the pointer is on it. | — | `crates/platform/src/display.rs` |
| `Appearance` | Whether the application follows the system or shows itself light or dark. | `crates/catalog/src/catalog_window.rs` | `crates/platform/src/appearance.rs` |
| `ApplicationError` | Why `Application::new` could not start: the renderer could not be created, or the style sheet does not hold the classes of the kit where the components look for them. | `crates/catalog/src/catalog.rs` | `crates/morok/src/application_error.rs` |
| `RendererError` | Why the renderer could not do what it was asked: create the GPU resources of an application, or read the SVG of an icon. | `crates/catalog/src/gallery.rs` | `crates/platform/src/renderer_error.rs` |
| `register_font` | Registers the fonts of a file for the process, before the first window, so that a `--font-…` token names them by their family. | `crates/catalog/src/main.rs` | `crates/platform/src/text/font_registration.rs` |
| `FontError` | Why `register_font` registered no font: nothing lies at the path, the file is no font, or the system refused it. | — | `crates/platform/src/text/font_error.rs` |
| `CanvasPainter` | The trait of what draws the canvases of an application. | `crates/catalog/src/disk_map_painter.rs` | `crates/platform/src/canvas/canvas_painter.rs` |
| `CanvasEncoder` | What a painter draws one canvas through: fills, the theme, the Metal encoder. | `crates/catalog/src/disk_map_painter.rs` | `crates/platform/src/canvas/canvas_encoder.rs` |
| `CanvasRegion` | Where a canvas lies on its window, and the scale of its pixels. | — | `crates/platform/src/canvas/canvas_region.rs` |
| `RingSector` | The part of a ring between two angles, which a painter fills. | `crates/catalog/src/sunburst.rs` | `crates/platform/src/canvas/ring_sector.rs` |
| `Picture` | A picture the application added, held while a handle to it lives; `id` names it to an image. | `crates/catalog/src/gallery.rs` | `crates/platform/src/media/picture.rs` |
| `BgraPixels` | The pixels of a picture the application decoded or drew itself, for `Application::add_pixels`. | — | `crates/platform/src/media/bgra_pixels.rs` |
| `VideoSource` | The trait of where the frames of a video come from: a player of the application. | — | `crates/platform/src/media/video_source.rs` |
| `VideoStream` | A stream of video frames the application shows, held while the value lives; `id` names it to a video. | — | `crates/morok/src/video_stream.rs` |
| `VideoFrame` | One frame of a video: BGRA pixels on an `IOSurface`, as a player gives them. | — | `crates/platform/src/media/video_frame.rs` |
| `UnsupportedFrame` | Why `VideoFrame::new` refused a pixel buffer. | — | `crates/platform/src/media/unsupported_frame.rs` |
| `FrameImage` | The pixels of a frame, as `Window::frame_image` gives them. | `crates/catalog/tests/wire_main_path.rs` | `crates/platform/src/frame_image.rs` |
| `FrameStatistics` | What the frame loop of a window has done, as `Window::frame_statistics` gives it. | — | `crates/platform/src/frame_statistics.rs` |
| `AtlasStatistics` | The state of the glyph atlases, as `Application::atlas_statistics` gives it. | — | `crates/platform/src/atlas_statistics.rs` |
| `AtlasUsage` | How full one glyph atlas is: a part of `AtlasStatistics`. | — | `crates/platform/src/atlas_usage.rs` |
| `MainSender` | What a thread of the application hands its results to the main thread through, as `Application::main_sender` gives it. | `crates/catalog/src/pages/rows_page.rs` | `crates/platform/src/main_sender.rs` |
| `Timer` | Work by time, as `Application::after` and `Application::every` give it: it runs while the value lives. | `crates/catalog/src/page_work.rs` | `crates/platform/src/timer.rs` |
| `components` | The module of the components and the view. | `crates/catalog/src/pages` | `crates/components/src/lib.rs` |
| `core` | The module of the element tree and its vocabulary: IDs, events, keys, geometry. | `crates/catalog/src/catalog_window.rs` | `crates/core/src/lib.rs` |
| `reactive` | The module of the signal graph. | `crates/catalog/src/catalog.rs` | `crates/reactive/src/lib.rs` |
| `style` | The module of compiled styles: classes, tokens, declarations, themes. | `crates/catalog/src/token_set.rs` | `crates/style/src/lib.rs` |

## The components: `morok::components`

Beside the names of the table the module holds three modules: `view`, in the last table;
`tokens`, with the `TOKENS` of the kit and their values `LIGHT` and `DARK`; and `styles`, with
the `CLASSES` and the `STYLE_SHEET` of the kit. `Styles::of_kit` is built of the last two.

| Name | What it is for | In the catalog | Source |
|---|---|---|---|
| `Button` | A push button with a label. | `crates/catalog/src/pages/buttons_page.rs` | `crates/components/src/button.rs` |
| `IconButton` | A button that shows an icon; may be a toggle. | `crates/catalog/src/pages/buttons_page.rs` | `crates/components/src/icon_button.rs` |
| `TextField` | One line of text the user edits. | `crates/catalog/src/pages/text_fields_page.rs` | `crates/components/src/text_field.rs` |
| `SearchField` | One line for what to search for, with a magnifier. | `crates/catalog/src/pages/text_fields_page.rs` | `crates/components/src/search_field.rs` |
| `TextArea` | Text the user edits in lines that wrap and scroll. | `crates/catalog/src/pages/text_fields_page.rs` | `crates/components/src/text_area.rs` |
| `Checkbox` | A check box with its label. | `crates/catalog/src/pages/controls_page.rs` | `crates/components/src/checkbox.rs` |
| `Switch` | A switch with its label. | `crates/catalog/src/pages/controls_page.rs` | `crates/components/src/switch.rs` |
| `RadioGroup` | Radio buttons of which one is chosen. | `crates/catalog/src/pages/controls_page.rs` | `crates/components/src/radio_group.rs` |
| `SegmentedControl` | Segments side by side of which one is chosen. | `crates/catalog/src/pages/controls_page.rs` | `crates/components/src/segmented_control.rs` |
| `Slider` | A thumb on a rail that picks a number of a range. | `crates/catalog/src/pages/controls_page.rs` | `crates/components/src/slider.rs` |
| `ProgressBar` | A bar that shows how far a task has come. | `crates/catalog/src/pages/controls_page.rs` | `crates/components/src/progress_bar.rs` |
| `Spinner` | A ring that turns while something is under way. | `crates/catalog/src/pages/controls_page.rs` | `crates/components/src/spinner.rs` |
| `Select` | A box that holds one of several options and drops a list of them down. | `crates/catalog/src/pages/pickers_page.rs` | `crates/components/src/select.rs` |
| `Combobox` | A text field with a list of options that narrows to what is typed. | `crates/catalog/src/pages/pickers_page.rs` | `crates/components/src/combobox.rs` |
| `NoOptions` | The state of a component that chooses among options before its first: it does not mount. | — | `crates/components/src/no_options.rs` |
| `WithOptions` | The state of a component that chooses among options once it has one: it mounts. | — | `crates/components/src/with_options.rs` |
| `List` | Rows of text the user selects from, as many as there may be. | `crates/catalog/src/pages/collections_page.rs` | `crates/components/src/list.rs` |
| `RowList` | Rows the application composes and the user opens, as many as there may be. | `crates/catalog/src/pages/rows_page.rs` | `crates/components/src/row_list.rs` |
| `RowMenu` | One menu for the rows of a `RowList`, each row with commands of its own. | — | `crates/components/src/row_menu.rs` |
| `RowSelection` | Whether a list or a table selects one row or several. | `crates/catalog/src/pages/collections_page.rs` | `crates/components/src/row_selection.rs` |
| `RowStack` | Rows of any height, as many as there may be, that hold the row in view in place. | `crates/catalog/src/pages/feed_page.rs` | `crates/components/src/row_stack.rs` |
| `Tree` | Items in levels that open and close. | `crates/catalog/src/pages/collections_page.rs` | `crates/components/src/tree.rs` |
| `TreeItem` | An item of a tree: a key, a label and the items under it. | `crates/catalog/src/pages/collections_page.rs` | `crates/components/src/tree.rs` |
| `Tabs` | Tabs side by side of which one is selected. | `crates/catalog/src/pages/collections_page.rs` | `crates/components/src/tabs.rs` |
| `Table` | Rows of cells in columns the user resizes, moves and sorts by. | `crates/catalog/src/pages/table_page.rs` | `crates/components/src/table.rs` |
| `TableColumn` | A column of a table: its key, title, width and alignment. | `crates/catalog/src/pages/table_page.rs` | `crates/components/src/table_column.rs` |
| `CellAlignment` | The side of a column its texts stand at. | `crates/catalog/src/pages/table_page.rs` | `crates/components/src/cell_alignment.rs` |
| `TableSort` | The column the rows of a table are sorted by, and the order. | — | `crates/components/src/table_sort.rs` |
| `SortOrder` | Ascending or descending. | — | `crates/components/src/sort_order.rs` |
| `Toolbar` | The bar at the top of a window. | `crates/catalog/src/catalog_window.rs` | `crates/components/src/toolbar.rs` |
| `StatusBar` | The bar at the bottom of a window. | `crates/catalog/src/catalog_window.rs` | `crates/components/src/status_bar.rs` |
| `Sidebar` | The column at the side of a window that leads to its places. | `crates/catalog/src/catalog_window.rs` | `crates/components/src/sidebar.rs` |
| `SidebarItem` | A place a sidebar leads to: its name, icon and detail. | `crates/catalog/src/catalog_window.rs` | `crates/components/src/sidebar_item.rs` |
| `SplitView` | Panes along an axis with dividers the user drags. | `crates/catalog/src/catalog_window.rs` | `crates/components/src/split_view.rs` |
| `SplitPane` | A pane of a split view of a length of its own: what it shows and how long it is. | `crates/catalog/src/catalog_window.rs` | `crates/components/src/split_pane.rs` |
| `NoFlexiblePane` | The state of a split view before it has the pane that takes the room the others leave: it does not mount. | — | `crates/components/src/no_flexible_pane.rs` |
| `WithFlexiblePane` | The state of a split view once it has the pane that takes the room the others leave: it mounts. | — | `crates/components/src/with_flexible_pane.rs` |
| `SplitAxis` | Whether a split view lays its panes side by side or one above another. | `crates/catalog/src/pages/scaffolding_page.rs` | `crates/components/src/split_axis.rs` |
| `ScrollView` | A region whose content scrolls under overlay scroll bars. | `crates/catalog/src/page.rs` | `crates/components/src/scroll_view.rs` |
| `Popover` | A floating panel that belongs to a control. | `crates/catalog/src/pages/overlays_page.rs` | `crates/components/src/popover.rs` |
| `Tooltip` | A short note that shows once the pointer has rested on a control. | `crates/catalog/src/pages/overlays_page.rs` | `crates/components/src/tooltip.rs` |
| `Menu` | A floating column of commands the kit draws. | `crates/catalog/src/pages/overlays_page.rs` | `crates/components/src/menu.rs` |
| `MenuItem` | A line of a menu: a command, a submenu or a separator. | `crates/catalog/src/pages/overlays_page.rs` | `crates/components/src/menu_item.rs` |
| `MenuCommand` | A line of a menu the user chooses: its handler, note, chord and icon; it enters a list of `MenuItem`s with `.into()`. | `crates/catalog/src/pages/overlays_page.rs` | `crates/components/src/menu_command.rs` |
| `ContextMenu` | The menu a press of the secondary button opens. | `crates/catalog/src/pages/overlays_page.rs` | `crates/components/src/context_menu.rs` |
| `Dialog` | A question in the middle of the window that the user answers before going on. | `crates/catalog/src/pages/overlays_page.rs` | `crates/components/src/dialog.rs` |
| `Sheet` | A panel that hangs from the top edge of the window with a question. | `crates/catalog/src/pages/overlays_page.rs` | `crates/components/src/sheet.rs` |
| `ToastStack` | The toasts of a window, stacked in its corner. | `crates/catalog/src/pages/overlays_page.rs` | `crates/components/src/toast_stack.rs` |
| `Toast` | A short note about what just happened. | `crates/catalog/src/pages/overlays_page.rs` | `crates/components/src/toast.rs` |
| `ToastTone` | What a toast tells of: success, a warning or danger. | `crates/catalog/src/pages/overlays_page.rs` | `crates/components/src/toast_tone.rs` |
| `Image` | A picture the application added. | `crates/catalog/src/pages/images_page.rs` | `crates/components/src/image.rs` |
| `Video` | The frames of a stream the application shows. | — | `crates/components/src/video.rs` |
| `KitIcon` | The icons of the kit. | `crates/catalog/src/pages/icons_page.rs` | `crates/components/src/kit_icon.rs` |
| `KIT_TOKENS` | The tokens file of the kit, for the build script of an application. | `crates/catalog/build.rs` | `crates/components/src/stylesheets.rs` |
| `STYLESHEETS` | The stylesheets of the components, for the build script of an application. | `crates/catalog/build.rs` | `crates/components/src/stylesheets.rs` |
| `StylesheetSource` | A stylesheet of the kit: its path and its text. | `crates/catalog/src/stylesheets.rs` | `crates/components/src/stylesheet_source.rs` |

## The view: `morok::components::view`

The first four are what every component uses. The rest serve a component that opens overlays of
its own, or a host that shows the surfaces in windows of its own, as the facade does: an
application built on the facade does not need them.

| Name | What it is for | In the catalog | Source |
|---|---|---|---|
| `Mount` | What a component is given: it creates elements and reaches the signal graph. | `crates/catalog/src/page_layout.rs` | `crates/components/src/view/mount.rs` |
| `ElementBuilder` | Gives one element its properties, children and handlers. | `crates/catalog/src/page_layout.rs` | `crates/components/src/view/element_builder.rs` |
| `Property` | A value that stays, or a signal or memo a property follows. | `crates/catalog/src/page_layout.rs` | `crates/components/src/view/property.rs` |
| `ElementEvent` | What reached an element: the pointer, a key, an assistive technology, an edit, a drag. | `crates/catalog/src/pages/images_page.rs` | `crates/components/src/view/element_event.rs` |
| `Surfaces` | The surfaces of an application: the world the effects of the signal graph act on, named in the type of every handler. | `crates/catalog/src/pages/images_page.rs` | `crates/components/src/view/surfaces.rs` |
| `Action` | The boxed form of a handler that is given the signal graph. | — | `crates/components/src/view/action.rs` |
| `ScrollArea` | How far a scroll element is scrolled, as `Mount::follow_scroll` reports it. | — | `crates/components/src/view/scroll_area.rs` |
| `Overlay` | An overlay as a component asks for it: its anchor, placement and interaction. | — | `crates/components/src/view/overlay.rs` |
| `OverlayAnchor` | What an overlay is placed against: an element or a point. | — | `crates/components/src/view/overlay_anchor.rs` |
| `OverlayInteraction` | What an overlay does with the pointer and the keyboard. | — | `crates/components/src/view/overlay_interaction.rs` |
| `OverlayPlace` | Where the host placed an overlay, as signals its content follows. | — | `crates/components/src/view/overlay_place.rs` |
| `OverlayGeometry` | Where the host of a window shows an overlay. | — | `crates/components/src/view/overlay_geometry.rs` |
| `NativeMenuChoice` | The handler of a line chosen in the menu of the system. | — | `crates/components/src/view/native_menu_choice.rs` |
| `Surface` | One surface: its tree and what the components registered for its elements. | — | `crates/components/src/view/surface.rs` |
| `SurfaceId` | The handle of a surface. | — | `crates/components/src/view/surface_id.rs` |
| `SurfaceFrame` | How the frame of a surface went. | — | `crates/components/src/view/surface_frame.rs` |
| `SurfaceStage` | The stages of the frame of a surface. | — | `crates/components/src/view/surface_stage.rs` |
