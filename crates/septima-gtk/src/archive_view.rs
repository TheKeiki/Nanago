use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use adw::subclass::prelude::*;
use gtk::prelude::*;
use gtk::{gdk, gio, glib, pango, CompositeTemplate, TemplateChild};

use septima_engine::{ArchiveEntry, ArchiveListing};

use crate::charset;
use crate::entry_object::EntryObject;
use crate::preview;

type DeleteCallback = Box<dyn Fn(Vec<String>)>;
type RenameCallback = Box<dyn Fn(String)>;
type ExtractAllCallback = Box<dyn Fn()>;
type UnlockCallback = Box<dyn Fn()>;
type AddCallback = Box<dyn Fn()>;
type ExtractSelectedCallback = Box<dyn Fn(Vec<String>)>;
/// Junk paths to delete, and how many files that is.
type CleanCallback = Box<dyn Fn(Vec<String>, usize)>;
/// Given the selected in-archive paths, stage them as real files (extract to a
/// scratch dir) and return those paths — or `None` to abort the drag.
/// The file entry to open with its default app (double-click or Enter).
type OpenCallback = Box<dyn Fn(ArchiveEntry)>;
type DragExtractCallback = Box<dyn Fn(Vec<String>) -> Option<Vec<std::path::PathBuf>>>;

/// Don't offer a drag that would stage gigabytes into the cache folder — past
/// this, the Extract button is the right tool. A folder counts for everything
/// inside it; the cap is a guard rail for disk space, not an accounting system.
/// (Staging happens when the drag is dropped, so it no longer stalls the start
/// of the drag — see `drag_provider`.)
const DRAG_EXTRACT_CAP_BYTES: u64 = 4 * 1024 * 1024 * 1024;

/// Starting width of the Name column, in pixels.
const NAME_COLUMN_WIDTH: i32 = 170;
/// What a cell adds around its text (padding, the column separator), and what
/// a header adds around its title (the sort arrow, bold type), in pixels.
const CELL_PADDING: i32 = 24;
const HEADER_EXTRA: i32 = 20;
/// Room for the always-visible vertical scrollbar and the pane divider.
const SCROLLBAR_ROOM: i32 = 32;
/// Bounds for the file list's width in the window of default size.
const MIN_LIST_WIDTH: i32 = 540;
const MAX_LIST_WIDTH: i32 = 840;

mod imp {
    use super::*;

    #[derive(Default, CompositeTemplate)]
    #[template(resource = "/io/github/TheKeiki/Nanago/archive_view.ui")]
    pub struct SeptimaArchiveView {
        #[template_child]
        pub status_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub selection_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub selection_separator: TemplateChild<gtk::Label>,
        #[template_child]
        pub column_view: TemplateChild<gtk::ColumnView>,
        #[template_child]
        pub columns_paned: TemplateChild<gtk::Paned>,
        #[template_child]
        pub delete_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub add_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub extract_selected_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub clean_button: TemplateChild<gtk::Button>,
        pub on_add: RefCell<Option<AddCallback>>,
        pub on_extract_selected: RefCell<Option<ExtractSelectedCallback>>,
        pub on_clean: RefCell<Option<CleanCallback>>,
        /// What Clean would remove from the open archive.
        pub junk: RefCell<septima_engine::JunkReport>,
        #[template_child]
        pub charset_button: TemplateChild<gtk::MenuButton>,
        /// The iconv code the names are shown with; shared with the Name column.
        pub decoder: Rc<RefCell<String>>,
        /// Id of the charset menu entry in use (`auto` until the user picks).
        pub charset_choice: RefCell<String>,
        pub charset_action: RefCell<Option<gio::SimpleAction>>,
        /// The listing on screen, to show again under another charset.
        pub loaded: RefCell<Option<ArchiveListing>>,
        #[template_child]
        pub preview_toggle: TemplateChild<gtk::ToggleButton>,
        #[template_child]
        pub preview_stack: TemplateChild<gtk::Stack>,
        #[template_child]
        pub empty_page: TemplateChild<adw::StatusPage>,
        #[template_child]
        pub info_page: TemplateChild<adw::StatusPage>,
        #[template_child]
        pub preview_text: TemplateChild<gtk::TextView>,
        #[template_child]
        pub preview_picture: TemplateChild<gtk::Picture>,
        pub on_unlock: RefCell<Option<UnlockCallback>>,
        /// Bumped on every selection change; a preview result that comes back
        /// for an older number is stale and dropped.
        pub preview_gen: Cell<u64>,
        pub preview_cancel: RefCell<Option<septima_engine::CancelToken>>,
        pub preview_dir: RefCell<Option<PathBuf>>,
        /// The open archive and the password it was opened with.
        pub preview_source: RefCell<Option<(PathBuf, Option<String>)>>,
        pub on_delete: RefCell<Option<DeleteCallback>>,
        pub on_rename: RefCell<Option<RenameCallback>>,
        pub on_extract_all: RefCell<Option<ExtractAllCallback>>,
        pub on_drag_extract: RefCell<Option<DragExtractCallback>>,
        pub on_open: RefCell<Option<OpenCallback>>,
        /// Drag-out is off while the open archive is locked (encrypted, and
        /// its password wasn't given): nothing can be staged without it.
        pub drag_locked: Cell<bool>,
        /// The open archive's format can't be changed (RAR, ISO, ...): rename
        /// and delete stay off.
        pub read_only: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for SeptimaArchiveView {
        const NAME: &'static str = "SeptimaArchiveView";
        type Type = super::SeptimaArchiveView;
        type ParentType = adw::Bin;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
            klass.bind_template_callbacks();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for SeptimaArchiveView {
        fn constructed(&self) {
            self.parent_constructed();

            // Leftovers of a previous run are disposable.
            let _ = std::fs::remove_dir_all(preview::base_dir());

            // The charset menu: one radio action, `charset.set`, whose state
            // is the id of the entry in use.
            self.decoder.replace("UTF-8".to_string());
            let group = gio::SimpleActionGroup::new();
            let action = gio::SimpleAction::new_stateful("set", Some(glib::VariantTy::STRING), &"auto".to_variant());
            let weak = self.obj().downgrade();
            action.connect_activate(move |_, param| {
                let id = param.and_then(|p| p.str().map(str::to_owned));
                if let (Some(view), Some(id)) = (weak.upgrade(), id) {
                    view.set_charset(&id);
                }
            });
            group.add_action(&action);
            self.obj().insert_action_group("charset", Some(&group));
            self.charset_action.replace(Some(action));

            // Delete and F2 act on the list only while it has focus, so the
            // same keys keep working in text fields (see about::Scope).
            let keys = gtk::ShortcutController::new();
            keys.set_scope(gtk::ShortcutScope::Local);
            for (action, accel, scope) in crate::about::SHORTCUTS {
                if *scope == crate::about::Scope::ArchiveList {
                    keys.add_shortcut(gtk::Shortcut::new(
                        gtk::ShortcutTrigger::parse_string(accel),
                        Some(gtk::NamedAction::new(action)),
                    ));
                }
            }
            self.column_view.add_controller(keys);

            // The model is built per archive in `load`: a tree of rows, not a
            // flat list.
            // Every column starts at the width its own text needs (measured
            // with the font and language in use) and none of them stretches:
            // GTK gives a stretching column the free space on top of whatever
            // width the user dragged it to, so it springs back when shrunk.
            // With fixed widths, dragging a header edge changes only that
            // column and the list scrolls sideways when the columns outgrow
            // the pane.
            let view = &*self.column_view;
            let type_samples = [gettext("File folder"), gettext("{} File").replacen("{}", "WEBP", 1)];
            let size_title = gettext("Size");
            let packed_title = gettext("Packed");
            let type_title = gettext("Type");
            let modified_title = gettext("Modified");
            let crc_title = gettext("CRC");
            let size_width = column_width(view, &size_title, &["999.9 MB"]);
            let packed_width = column_width(view, &packed_title, &["999.9 MB"]);
            let type_width = column_width(view, &type_title, &[&type_samples[0], &type_samples[1]]);
            let modified_width = column_width(view, &modified_title, &["2026-12-28 23:59:59"]);
            let crc_width = column_width(view, &crc_title, &["FFFFFFFF"]);
            view.append_column(&name_column(self.decoder.clone()));
            view.append_column(&text_column(
                &size_title,
                size_width,
                |e| glib::format_size(e.size).to_string(),
                by_entry(|a, b| a.size.cmp(&b.size)),
            ));
            view.append_column(&text_column(
                &packed_title,
                packed_width,
                |e| e.packed_size.map(|s| glib::format_size(s).to_string()).unwrap_or_default(),
                by_entry(|a, b| a.packed_size.cmp(&b.packed_size)),
            ));
            view.append_column(&text_column(&type_title, type_width, type_label, |a, b| a.cmp_type(b)));
            view.append_column(&text_column(
                &modified_title,
                modified_width,
                short_time,
                by_entry(|a, b| a.modified.cmp(&b.modified)),
            ));
            view.append_column(&text_column(
                &crc_title,
                crc_width,
                |e| e.crc.clone().unwrap_or_default(),
                by_entry(|a, b| a.crc.cmp(&b.crc)),
            ));

            // Give the list the room those columns add up to (plus the
            // vertical scrollbar), so a fresh window shows them all. The cap
            // keeps the preview pane from being squeezed out in a window of
            // the default size.
            let columns_width = NAME_COLUMN_WIDTH + size_width + packed_width + type_width + modified_width + crc_width;
            self.columns_paned
                .set_position((columns_width + SCROLLBAR_ROOM).clamp(MIN_LIST_WIDTH, MAX_LIST_WIDTH));

            // Double-click or Enter on a row: a folder opens or closes, a
            // file goes to the window, which opens it with its default app.
            self.column_view.connect_activate(glib::clone!(
                #[weak(rename_to = imp)]
                self,
                move |view, position| {
                    let Some(row) = view
                        .model()
                        .and_then(|model| model.item(position))
                        .and_downcast::<gtk::TreeListRow>()
                    else {
                        return;
                    };
                    if row.is_expandable() {
                        row.set_expanded(!row.is_expanded());
                        return;
                    }
                    let Some(obj) = row.item().and_downcast::<EntryObject>() else {
                        return;
                    };
                    let entry = obj.entry().clone();
                    if entry.is_dir {
                        return;
                    }
                    // Nothing to open until the archive is unlocked: send the
                    // user to the same Unlock the preview pane offers.
                    if imp.drag_locked.get() && entry.encrypted {
                        if let Some(unlock) = imp.on_unlock.borrow().as_ref() {
                            unlock();
                        }
                        return;
                    }
                    if let Some(open) = imp.on_open.borrow().as_ref() {
                        open(entry);
                    }
                }
            ));

            // Drag entries out of the archive. The drag starts at once; the
            // window-side handler stages the selection as real files (an
            // on-the-spot extract) only when the drop target asks for them,
            // and the receiver — GNOME Files, a desktop, any app that takes
            // files — then gets that list. Returning no provider quietly
            // aborts.
            let drag = gtk::DragSource::new();
            drag.set_actions(gdk::DragAction::COPY);
            drag.connect_prepare(glib::clone!(
                #[weak(rename_to = imp)]
                self,
                #[upgrade_or]
                None,
                move |_, x, y| {
                    if imp.drag_locked.get() {
                        crate::drag_provider::log("prepare: aborted, archive is locked");
                        return None;
                    }
                    // Dragging a row that isn't selected yet picks it first,
                    // as file managers do: GTK only selects on release, so
                    // without this the drag would start with nothing selected.
                    select_row_under_pointer(&imp.column_view, x, y);
                    let (paths, total) = imp.obj().selected_entries();
                    if paths.is_empty() || total > DRAG_EXTRACT_CAP_BYTES {
                        crate::drag_provider::log(&format!(
                            "prepare: aborted (selected {} entries, {total} bytes)",
                            paths.len()
                        ));
                        return None;
                    }
                    crate::drag_provider::log(&format!("prepare: dragging {paths:?}, {total} bytes"));
                    let view = imp.obj().downgrade();
                    let provider = crate::drag_provider::LazyFiles::new(move || {
                        let view = view.upgrade()?;
                        let stage = view.imp().on_drag_extract.borrow();
                        let staged = stage.as_ref().and_then(|cb| cb(paths.clone()));
                        staged
                    });
                    Some(provider.upcast::<gdk::ContentProvider>())
                }
            ));
            drag.connect_drag_begin(|_, _| crate::drag_provider::log("drag-begin"));
            drag.connect_drag_cancel(|_, _, reason| {
                crate::drag_provider::log(&format!("drag-cancel: {reason:?}"));
                false
            });
            drag.connect_drag_end(|_, _, delete| {
                crate::drag_provider::log(&format!("drag-end (delete={delete})"));
            });
            self.column_view.add_controller(drag);
        }
    }

    impl WidgetImpl for SeptimaArchiveView {}
    impl BinImpl for SeptimaArchiveView {}

    #[gtk::template_callbacks]
    impl SeptimaArchiveView {
        pub(super) fn update_selection_sensitivity(&self, selection: &gtk::MultiSelection) {
            let n = selection.selection().size();
            let editable = !self.read_only.get();
            self.delete_button.set_sensitive(editable && n >= 1);
            self.extract_selected_button.set_sensitive(n >= 1);
            self.add_button.set_sensitive(editable);
            let junk = self.junk.borrow().files;
            self.clean_button.set_sensitive(editable && junk > 0);

            let why = gettext("This archive format is read-only");
            self.add_button.set_tooltip_text(Some(&if editable { gettext("Add Files to Archive") } else { why.clone() }));
            self.clean_button.set_tooltip_text(Some(&if !editable {
                why
            } else if junk == 0 {
                gettext("No junk files found")
            } else {
                gettextrs::ngettext("Remove {} junk file", "Remove {} junk files", junk as u32)
                    .replacen("{}", &junk.to_string(), 1)
            }));
        }

        #[template_callback]
        fn on_add_clicked(&self) {
            if let Some(cb) = self.on_add.borrow().as_ref() {
                cb();
            }
        }

        #[template_callback]
        fn on_extract_selected_clicked(&self) {
            let paths = self.obj().selected_paths();
            if paths.is_empty() {
                return;
            }
            if let Some(cb) = self.on_extract_selected.borrow().as_ref() {
                cb(paths);
            }
        }

        #[template_callback]
        fn on_clean_clicked(&self) {
            let report = self.junk.borrow().clone();
            if report.paths.is_empty() {
                return;
            }
            if let Some(cb) = self.on_clean.borrow().as_ref() {
                cb(report.paths, report.files);
            }
        }

        #[template_callback]
        fn on_preview_toggled(&self) {
            self.obj().schedule_preview();
        }

        #[template_callback]
        fn on_preview_unlock_clicked(&self) {
            if let Some(cb) = self.on_unlock.borrow().as_ref() {
                cb();
            }
        }

        #[template_callback]
        pub(super) fn on_extract_all_clicked(&self) {
            if let Some(cb) = self.on_extract_all.borrow().as_ref() {
                cb();
            }
        }

        #[template_callback]
        pub(super) fn on_delete_clicked(&self) {
            let paths = self.obj().selected_paths();
            if let Some(cb) = self.on_delete.borrow().as_ref() {
                cb(paths);
            }
        }

        #[template_callback]
        pub(super) fn on_rename_clicked(&self) {
            if let Some(path) = self.obj().selected_paths().into_iter().next() {
                if let Some(cb) = self.on_rename.borrow().as_ref() {
                    cb(path);
                }
            }
        }
    }
}

glib::wrapper! {
    pub struct SeptimaArchiveView(ObjectSubclass<imp::SeptimaArchiveView>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Default for SeptimaArchiveView {
    fn default() -> Self {
        glib::Object::new()
    }
}

impl SeptimaArchiveView {
    /// Replace the displayed contents with `listing`.
    pub fn load(&self, listing: &ArchiveListing) {
        let imp = self.imp();
        // Another archive starts over with autodetection; reloading the same
        // one (after an edit) keeps what the user picked.
        let same = imp.loaded.borrow().as_ref().is_some_and(|l| l.path == listing.path);
        if !same {
            imp.charset_choice.replace("auto".to_string());
        }
        self.show_listing_with_charset(listing);
    }

    /// Show the names under another charset (menu entry `id`).
    fn set_charset(&self, id: &str) {
        let imp = self.imp();
        imp.charset_choice.replace(id.to_string());
        let listing = imp.loaded.borrow().clone();
        match listing {
            Some(listing) => self.show_listing_with_charset(&listing),
            None => self.sync_charset_menu(),
        }
    }

    /// Resolve the charset in use ("auto" guesses it from the names).
    fn resolve_charset(&self, listing: &ArchiveListing) -> String {
        let choice = self.imp().charset_choice.borrow().clone();
        let picked = charset::choice(&choice);
        if picked.id == "auto" {
            charset::detect(listing.entries.iter().map(|e| e.path.as_str())).to_string()
        } else {
            picked.code.to_string()
        }
    }

    fn sync_charset_menu(&self) {
        let imp = self.imp();
        let id = imp.charset_choice.borrow().clone();
        let picked = charset::choice(&id);
        if let Some(action) = imp.charset_action.borrow().as_ref() {
            action.set_state(&picked.id.to_variant());
        }
        let code = imp.decoder.borrow().clone();
        let label = if picked.id == "auto" {
            if code == "UTF-8" {
                gettext("Autodetect Charset")
            } else {
                gettext("Autodetect Charset ({})").replacen("{}", &charset::label_for_code(&code), 1)
            }
        } else {
            gettext(picked.label)
        };
        imp.charset_button.set_label(&label);
    }

    /// The iconv code names are shown with right now.
    pub fn charset_code(&self) -> String {
        self.imp().decoder.borrow().clone()
    }

    /// A key (raw-byte path) as readable text under the charset in use.
    pub fn decode_path(&self, key: &str) -> String {
        charset::decode_key(key, &self.imp().decoder.borrow())
    }

    /// The charset for file contents: only when the user picked one.
    fn manual_text_charset(&self) -> Option<String> {
        let id = self.imp().charset_choice.borrow().clone();
        let code = charset::choice(&id).code;
        (!code.is_empty()).then(|| code.to_string())
    }

    fn show_listing_with_charset(&self, listing: &ArchiveListing) {
        let imp = self.imp();
        imp.loaded.replace(Some(listing.clone()));
        let code = self.resolve_charset(listing);
        imp.decoder.replace(code);
        self.sync_charset_menu();
        // Folders come from the paths (7zz lists them late, or not at all), so
        // build the tree and give GTK one level at a time.
        let nodes = septima_engine::build_tree(&listing.entries);
        let roots = gio::ListStore::new::<EntryObject>();
        for node in &nodes {
            roots.append(&EntryObject::from_node(node));
        }
        let tree = gtk::TreeListModel::new(roots, false, false, |item| {
            item.downcast_ref::<EntryObject>()
                .and_then(|row| row.children())
                .map(|store| store.upcast::<gio::ListModel>())
        });
        imp.junk.replace(septima_engine::find_junk(&listing.entries));
        // Sorting happens above the tree: the rows keep their expanded state
        // and each folder's contents are ordered among themselves. With no
        // column picked the rows stay in archive order.
        let sorted = gtk::SortListModel::new(
            Some(tree.clone()),
            Some(gtk::TreeListRowSorter::new(imp.column_view.sorter())),
        );
        let selection = gtk::MultiSelection::new(Some(sorted));
        let weak = self.downgrade();
        selection.connect_selection_changed(move |selection, _, _| {
            if let Some(view) = weak.upgrade() {
                view.imp().update_selection_sensitivity(selection);
                view.refresh_selection_status();
                view.schedule_preview();
            }
        });
        imp.column_view.set_model(Some(&selection));
        imp.update_selection_sensitivity(&selection);
        imp.status_label.set_label(&status_text(listing, septima_engine::count_folders(&nodes)));
        self.refresh_selection_status();
        self.schedule_preview();

        // One top-level folder is the usual shape (an archive of a project
        // folder): open it so its contents show, as MacZip does.
        if let [only] = nodes.as_slice() {
            if only.entry.is_dir {
                if let Some(row) = tree.row(0) {
                    row.set_expanded(true);
                }
            }
        }
    }

    /// In-archive paths of the currently selected entries.
    fn selected_paths(&self) -> Vec<String> {
        self.selected_entries().0
    }

    /// The selected rows' entries, in list order.
    fn selected_objects(&self) -> Vec<EntryObject> {
        let Some(selection) = self.imp().column_view.model().and_downcast::<gtk::MultiSelection>() else {
            return Vec::new();
        };
        let bitset = selection.selection();
        (0..bitset.size())
            .filter_map(|i| selection.item(bitset.nth(i as u32)))
            .filter_map(|obj| obj.downcast::<gtk::TreeListRow>().ok())
            .filter_map(|row| row.item().and_downcast::<EntryObject>())
            .collect()
    }

    /// Every selected row as (path, size, files inside).
    fn selected_rows(&self) -> Vec<(String, u64, usize)> {
        self.selected_objects()
            .into_iter()
            .map(|obj| {
                let entry = obj.entry();
                let files = if entry.is_dir { obj.file_count() } else { 1 };
                (entry.path.clone(), entry.size, files)
            })
            .collect()
    }

    /// The selection without rows inside another selected folder or repeated:
    /// (path, size, files) for each, so totals count every piece once.
    fn selected_unique(&self) -> Vec<(String, u64, usize)> {
        let picked = self.selected_rows();
        let all: Vec<String> = picked.iter().map(|(path, _, _)| path.clone()).collect();
        let kept = septima_engine::prune_nested(&all);
        let kept_set: HashSet<&str> = kept.iter().map(String::as_str).collect();
        let mut counted: HashSet<String> = HashSet::new();
        picked
            .into_iter()
            .filter(|(path, _, _)| kept_set.contains(path.as_str()) && counted.insert(path.clone()))
            .collect()
    }

    /// The selected in-archive paths plus their total size. A folder stands
    /// for everything inside it, so paths inside another selected folder (or
    /// repeated) are dropped, and the size counts each piece once.
    fn selected_entries(&self) -> (Vec<String>, u64) {
        let unique = self.selected_unique();
        let total = unique.iter().map(|(_, size, _)| *size).sum();
        (unique.into_iter().map(|(path, _, _)| path).collect(), total)
    }

    /// Status bar, right side: how much is selected ("Selected 3 files (1.2 MB)").
    fn refresh_selection_status(&self) {
        let unique = self.selected_unique();
        let label = &self.imp().selection_label;
        let separator = &self.imp().selection_separator;
        separator.set_visible(!unique.is_empty());
        if unique.is_empty() {
            label.set_label("");
            return;
        }
        let size: u64 = unique.iter().map(|(_, size, _)| *size).sum();
        let files: usize = unique.iter().map(|(_, _, files)| *files).sum();
        label.set_label(
            &gettext("Selected {} ({})")
                .replacen("{}", &glib::format_size(size), 1)
                .replacen("{}", &ngettext_files(files), 1),
        );
    }

    /// Delete the selection, as the Delete button does. Nothing when empty.
    pub fn request_delete(&self) {
        if !self.imp().read_only.get() && !self.selected_paths().is_empty() {
            self.imp().on_delete_clicked();
        }
    }

    /// Rename the selected entry, as the Rename button does. Only with exactly
    /// one entry selected — the button is insensitive otherwise.
    pub fn request_rename(&self) {
        if !self.imp().read_only.get() && self.selected_paths().len() == 1 {
            self.imp().on_rename_clicked();
        }
    }

    /// Register the handler run when the user asks to delete the current
    /// selection (one or more entries).
    pub fn connect_delete_requested<F: Fn(Vec<String>) + 'static>(&self, f: F) {
        self.imp().on_delete.replace(Some(Box::new(f)));
    }

    /// Register the handler run by the Add button.
    pub fn connect_add_requested<F: Fn() + 'static>(&self, f: F) {
        self.imp().on_add.replace(Some(Box::new(f)));
    }

    /// Register the handler run by the Extract button, with the selected paths.
    pub fn connect_extract_selected_requested<F: Fn(Vec<String>) + 'static>(&self, f: F) {
        self.imp().on_extract_selected.replace(Some(Box::new(f)));
    }

    /// Register the handler run by the Clean button: the junk paths to delete
    /// and how many files that covers.
    pub fn connect_clean_requested<F: Fn(Vec<String>, usize) + 'static>(&self, f: F) {
        self.imp().on_clean.replace(Some(Box::new(f)));
    }

    /// Register the handler run when a file entry is activated (double-click
    /// or Enter): it should open the file with its default app.
    pub fn connect_open_requested<F: Fn(ArchiveEntry) + 'static>(&self, f: F) {
        self.imp().on_open.replace(Some(Box::new(f)));
    }

    /// Register the handler run by the Unlock button of the preview pane.
    pub fn connect_unlock_requested<F: Fn() + 'static>(&self, f: F) {
        self.imp().on_unlock.replace(Some(Box::new(f)));
    }

    /// Tell the preview which archive is open (and its password), or `None`
    /// when it was closed. Also resets the pane.
    pub fn set_preview_source(&self, archive: Option<PathBuf>, password: Option<String>) {
        self.imp().preview_source.replace(archive.map(|path| (path, password)));
        self.schedule_preview();
    }

    /// Stop whatever preview is running or shown and delete its scratch files.
    fn clear_preview(&self) {
        let imp = self.imp();
        if let Some(token) = imp.preview_cancel.take() {
            token.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        if let Some(dir) = imp.preview_dir.take() {
            let _ = gio::spawn_blocking(move || std::fs::remove_dir_all(dir));
        }
        imp.preview_picture.set_paintable(None::<&gdk::Paintable>);
        imp.preview_text.buffer().set_text("");
    }

    fn show_message(&self, title: &str, description: &str) {
        let imp = self.imp();
        imp.empty_page.set_title(title);
        imp.empty_page.set_description(Some(description));
        imp.preview_stack.set_visible_child_name("empty");
    }

    /// React to a new selection: debounce, extract and show one entry.
    fn schedule_preview(&self) {
        let imp = self.imp();
        let generation = imp.preview_gen.get() + 1;
        imp.preview_gen.set(generation);
        self.clear_preview();
        if !imp.preview_toggle.is_active() {
            return;
        }
        let picked = self.selected_objects();
        match picked.as_slice() {
            [] => self.show_message(&gettext("Preview"), &gettext("Select a file to preview it here.")),
            [one] => self.preview_one(one, generation),
            many => {
                let n = many.len();
                let text = gettextrs::ngettext("{} entry selected", "{} entries selected", n as u32)
                    .replacen("{}", &n.to_string(), 1);
                self.show_message(&gettext("Preview"), &text);
            }
        }
    }

    fn preview_one(&self, obj: &EntryObject, generation: u64) {
        let imp = self.imp();
        let entry = obj.entry().clone();
        if entry.is_dir {
            self.show_info(&entry, Some(obj.file_count()), None);
            return;
        }
        if imp.drag_locked.get() && entry.encrypted {
            imp.preview_stack.set_visible_child_name("locked");
            return;
        }
        let kind = preview::classify(&entry);
        let source = imp.preview_source.borrow().clone();
        let Some((archive, password)) = source.filter(|_| kind != preview::Kind::None) else {
            self.show_info(&entry, None, None);
            return;
        };
        // Arrow-keying through the list shouldn't extract every row it passes.
        let weak = self.downgrade();
        glib::timeout_add_local_once(Duration::from_millis(250), move || {
            if let Some(view) = weak.upgrade() {
                if view.imp().preview_gen.get() == generation {
                    view.start_preview(generation, entry, kind, archive, password);
                }
            }
        });
    }

    fn start_preview(
        &self,
        generation: u64,
        entry: ArchiveEntry,
        kind: preview::Kind,
        archive: PathBuf,
        password: Option<String>,
    ) {
        let imp = self.imp();
        imp.preview_stack.set_visible_child_name("loading");
        let token = septima_engine::new_cancel_token();
        imp.preview_cancel.replace(Some(token.clone()));
        let dir = preview::base_dir().join(format!("p-{generation}-{}", glib::monotonic_time()));
        imp.preview_dir.replace(Some(dir.clone()));
        let text_charset = self.manual_text_charset();
        let weak = self.downgrade();
        glib::spawn_future_local(async move {
            let job = entry.clone();
            let result = gio::spawn_blocking(move || {
                preview::load(&archive, password, &job, kind, &dir, &token, text_charset.as_deref())
            })
            .await;
            let Some(view) = weak.upgrade() else { return };
            if view.imp().preview_gen.get() != generation {
                return;
            }
            match result {
                Ok(data) => view.apply_preview(&entry, data),
                Err(_) => view.show_info(&entry, None, Some(gettext("The preview task failed."))),
            }
        });
    }

    fn apply_preview(&self, entry: &ArchiveEntry, data: preview::Data) {
        let imp = self.imp();
        match data {
            preview::Data::Text { mut text, truncated } => {
                if truncated {
                    text.push_str(&format!("\n\n… {}", gettext("(preview truncated at 1 MB)")));
                }
                imp.preview_text.buffer().set_text(&text);
                imp.preview_stack.set_visible_child_name("text");
            }
            preview::Data::Image(path) => match gdk::Texture::from_filename(&path) {
                Ok(texture) => {
                    imp.preview_picture.set_paintable(Some(&texture));
                    imp.preview_stack.set_visible_child_name("image");
                }
                Err(_) => self.show_info(entry, None, Some(gettext("This image couldn't be decoded."))),
            },
            preview::Data::NoPreview => self.show_info(entry, None, None),
            preview::Data::Failed(msg) => self.show_info(entry, None, Some(msg)),
        }
    }

    /// The info card: name, sizes, date, method, CRC — or what's inside a
    /// folder. `note` goes on top (why there is no preview).
    fn show_info(&self, entry: &ArchiveEntry, folder_files: Option<usize>, note: Option<String>) {
        let imp = self.imp();
        let page = &imp.info_page;
        page.set_title(&self.decode_path(septima_engine::name_of(&entry.path)));
        page.set_icon_name(Some(if entry.is_dir { "folder-symbolic" } else { "text-x-generic-symbolic" }));
        let mut lines: Vec<String> = Vec::new();
        if let Some(note) = note {
            lines.push(note);
        }
        if let Some(files) = folder_files {
            lines.push(ngettext_files(files));
        }
        let size = glib::format_size(entry.size);
        lines.push(format!("{}: {size}", gettext("Size")));
        if let Some(packed) = entry.packed_size.filter(|_| !entry.is_dir) {
            lines.push(format!("{}: {}", gettext("Packed"), glib::format_size(packed)));
        }
        if !entry.is_dir {
            let when = short_time(entry);
            if !when.is_empty() {
                lines.push(format!("{}: {when}", gettext("Modified")));
            }
            if let Some(method) = &entry.method {
                lines.push(format!("{}: {method}", gettext("Method")));
            }
            if let Some(crc) = &entry.crc {
                lines.push(format!("{}: {crc}", gettext("CRC")));
            }
        }
        page.set_description(Some(&glib::markup_escape_text(&lines.join("\n"))));
        imp.preview_stack.set_visible_child_name("info");
    }

    /// Register the handler run when the user asks to extract everything.
    pub fn connect_extract_all_requested<F: Fn() + 'static>(&self, f: F) {
        self.imp().on_extract_all.replace(Some(Box::new(f)));
    }

    /// Register the handler run when the user asks to rename the current
    /// (single-entry) selection. Called with the entry's in-archive path.
    pub fn connect_rename_requested<F: Fn(String) + 'static>(&self, f: F) {
        self.imp().on_rename.replace(Some(Box::new(f)));
    }

    /// Turn rename and delete off for a format 7-Zip can only read (RAR, ISO,
    /// ...), with a tooltip that says why; back on for one it can write.
    pub fn set_read_only(&self, read_only: bool) {
        let imp = self.imp();
        imp.read_only.set(read_only);
        let delete_tip = if read_only {
            gettext("This archive format is read-only")
        } else {
            gettext("Delete Entries")
        };
        imp.delete_button.set_tooltip_text(Some(&delete_tip));
        if let Some(selection) = imp.column_view.model().and_downcast::<gtk::MultiSelection>() {
            imp.update_selection_sensitivity(&selection);
        }
    }

    /// Turn drag-out off (or back on) while the open archive is locked.
    pub fn set_drag_locked(&self, locked: bool) {
        self.imp().drag_locked.set(locked);
    }

    /// Register the drag-out handler: given the selected in-archive paths, it
    /// stages them as real files and returns those paths (`None` aborts the
    /// drag). Runs synchronously inside the drag gesture's prepare.
    pub fn connect_drag_extract<F>(&self, f: F)
    where
        F: Fn(Vec<String>) -> Option<Vec<std::path::PathBuf>> + 'static,
    {
        self.imp().on_drag_extract.replace(Some(Box::new(f)));
    }
}

/// The tree row under (`x`, `y`) in `view`, or `None` over the header or empty
/// space.
fn tree_row_at(view: &gtk::ColumnView, x: f64, y: f64) -> Option<gtk::TreeListRow> {
    let mut widget = view.pick(x, y, gtk::PickFlags::DEFAULT);
    while let Some(w) = widget {
        if let Some(expander) = w.downcast_ref::<gtk::TreeExpander>() {
            return expander.list_row();
        }
        if w.css_name() == "row" {
            // A cell in some other column: the Name cell of the same row
            // holds the tree expander.
            let mut cell = w.first_child();
            while let Some(c) = cell {
                if let Some(expander) = c.first_child().and_downcast::<gtk::TreeExpander>() {
                    return expander.list_row();
                }
                cell = c.next_sibling();
            }
            return None;
        }
        widget = w.parent();
    }
    None
}

/// Position of `row` in the list `view` shows. A row's own position is its
/// place in the tree, which is the same only while nothing is sorted, so that
/// is just the first guess.
fn position_of(model: &gtk::SelectionModel, row: &gtk::TreeListRow) -> Option<u32> {
    let is_row = |i: u32| model.item(i).is_some_and(|item| &item == row.upcast_ref::<glib::Object>());
    let guess = row.position();
    if is_row(guess) {
        return Some(guess);
    }
    (0..model.n_items()).find(|&i| is_row(i))
}

/// Select only the row under the pointer, unless it is already part of the
/// selection (so dragging a multi-selection keeps all of it).
fn select_row_under_pointer(view: &gtk::ColumnView, x: f64, y: f64) {
    let Some(selection) = view.model().and_downcast::<gtk::MultiSelection>() else {
        return;
    };
    let Some(row) = tree_row_at(view, x, y) else {
        return;
    };
    if let Some(position) = position_of(selection.upcast_ref(), &row) {
        if !selection.is_selected(position) {
            selection.select_item(position, true);
        }
    }
}

/// The entry behind a cell: the list items are tree rows wrapping them.
fn entry_of(item: &gtk::ListItem) -> Option<EntryObject> {
    item.item()
        .and_downcast::<gtk::TreeListRow>()
        .and_then(|row| row.item())
        .and_downcast::<EntryObject>()
}

/// The Name column: an expander for folders, an icon, and the entry's own
/// name (its last path component) rather than the whole path.
fn name_column(decoder: Rc<RefCell<String>>) -> gtk::ColumnViewColumn {
    let sort_decoder = decoder.clone();
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let icon = gtk::Image::new();
        let label = gtk::Label::builder()
            .xalign(0.0)
            .ellipsize(pango::EllipsizeMode::End)
            .build();
        let content = gtk::Box::builder().spacing(6).build();
        content.append(&icon);
        content.append(&label);
        let expander = gtk::TreeExpander::new();
        expander.set_child(Some(&content));
        item.set_child(Some(&expander));
    });
    factory.connect_bind(move |_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let Some(row) = item.item().and_downcast::<gtk::TreeListRow>() else {
            return;
        };
        let Some(obj) = row.item().and_downcast::<EntryObject>() else {
            return;
        };
        let expander = item.child().and_downcast::<gtk::TreeExpander>().unwrap();
        expander.set_list_row(Some(&row));
        let content = expander.child().and_downcast::<gtk::Box>().unwrap();
        let icon = content.first_child().and_downcast::<gtk::Image>().unwrap();
        let label = icon.next_sibling().and_downcast::<gtk::Label>().unwrap();
        let entry = obj.entry();
        let code = decoder.borrow();
        label.set_label(&charset::decode_key(septima_engine::name_of(&entry.path), &code));
        label.set_tooltip_text(Some(&charset::decode_key(&entry.path, &code)));
        icon.set_icon_name(Some(if entry.is_dir {
            "folder-symbolic"
        } else {
            "text-x-generic-symbolic"
        }));
    });
    factory.connect_unbind(|_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        if let Some(expander) = item.child().and_downcast::<gtk::TreeExpander>() {
            expander.set_list_row(None);
        }
    });

    let column = gtk::ColumnViewColumn::new(Some(&gettext("Name")), Some(factory));
    column.set_fixed_width(NAME_COLUMN_WIDTH);
    column.set_resizable(true);
    // Natural order, as file managers do: "a2" before "a10", case ignored,
    // folders and files mixed.
    column.set_sorter(Some(&entry_sorter(move |a, b| a.cmp_name(b, &sort_decoder.borrow()))));
    column
}

/// Build a text column whose cell text comes from `getter(&ArchiveEntry)`, at
/// `width` pixels to start with. Clicking its header orders the rows with
/// `sort`.
fn text_column(
    title: &str,
    width: i32,
    getter: impl Fn(&ArchiveEntry) -> String + 'static,
    sort: impl Fn(&EntryObject, &EntryObject) -> Ordering + 'static,
) -> gtk::ColumnViewColumn {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let label = gtk::Label::builder()
            .xalign(0.0)
            .ellipsize(pango::EllipsizeMode::End)
            .build();
        item.set_child(Some(&label));
    });
    factory.connect_bind(move |_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let Some(obj) = entry_of(item) else { return };
        let label = item.child().and_downcast::<gtk::Label>().unwrap();
        label.set_label(&getter(&obj.entry()));
    });

    let column = gtk::ColumnViewColumn::new(Some(title), Some(factory));
    column.set_fixed_width(width);
    column.set_resizable(true);
    column.set_sorter(Some(&entry_sorter(sort)));
    column
}

/// The width a column needs to show its title and the widest of `samples`
/// without cutting either, measured in the widget's own font.
fn column_width(view: &gtk::ColumnView, title: &str, samples: &[&str]) -> i32 {
    let text = |s: &str| view.create_pango_layout(Some(s)).pixel_size().0;
    let content = samples.iter().map(|s| text(s)).max().unwrap_or(0) + CELL_PADDING;
    // Header titles are bold, so they run wider than plain text.
    let header = text(title) * 115 / 100 + CELL_PADDING + HEADER_EXTRA;
    content.max(header)
}

/// A sorter that compares two rows' entries. Inside a `TreeListRowSorter` it is
/// handed the rows' items, i.e. `EntryObject`s.
fn entry_sorter(cmp: impl Fn(&EntryObject, &EntryObject) -> Ordering + 'static) -> gtk::CustomSorter {
    gtk::CustomSorter::new(move |a, b| match (a.downcast_ref::<EntryObject>(), b.downcast_ref::<EntryObject>()) {
        (Some(a), Some(b)) => cmp(a, b).into(),
        _ => Ordering::Equal.into(),
    })
}

/// Lift a comparison of two entries to one of two rows.
fn by_entry(cmp: fn(&ArchiveEntry, &ArchiveEntry) -> Ordering) -> impl Fn(&EntryObject, &EntryObject) -> Ordering + 'static {
    move |a, b| cmp(&a.entry(), &b.entry())
}

/// What the Type column says about an entry, as WinRAR does: "File folder",
/// "JPG File", or plain "File" without a usable extension.
pub(crate) fn type_label(entry: &ArchiveEntry) -> String {
    if entry.is_dir {
        return gettext("File folder");
    }
    match septima_engine::name_of(&entry.path).rsplit_once('.') {
        Some((stem, ext))
            if !stem.is_empty()
                && !ext.is_empty()
                && ext.len() <= 8
                && ext.chars().all(|c| c.is_ascii_alphanumeric()) =>
        {
            gettext("{} File").replacen("{}", &ext.to_uppercase(), 1)
        }
        _ => gettext("File"),
    }
}

/// Trim `7zz`'s fractional seconds: `2026-07-10 15:09:36.959` -> `2026-07-10 15:09:36`.
fn short_time(entry: &ArchiveEntry) -> String {
    match &entry.modified {
        Some(m) => m.split('.').next().unwrap_or(m).to_string(),
        None => String::new(),
    }
}

fn gettext(s: &str) -> String {
    gettextrs::gettext(s)
}

fn ngettext_files(n: usize) -> String {
    let template = gettextrs::ngettext("{} file", "{} files", n as u32);
    template.replacen("{}", &n.to_string(), 1)
}

fn ngettext_folders(n: usize) -> String {
    let template = gettextrs::ngettext("{} folder", "{} folders", n as u32);
    template.replacen("{}", &n.to_string(), 1)
}

/// Status bar, left side: "Archive 1.2 MB (original 3.4 MB) · 12 files · 3 folders".
fn status_text(listing: &ArchiveListing, folders: usize) -> String {
    let on_disk = std::fs::metadata(&listing.path).map(|m| m.len()).unwrap_or(0);
    gettext("Archive {} (original {}) with a total of {} and {}")
        .replacen("{}", &glib::format_size(on_disk), 1)
        .replacen("{}", &glib::format_size(listing.total_size()), 1)
        .replacen("{}", &ngettext_files(listing.file_count()), 1)
        .replacen("{}", &ngettext_folders(folders), 1)
}
