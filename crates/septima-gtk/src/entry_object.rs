use std::cell::{Cell, RefCell};

use gtk::subclass::prelude::*;
use gtk::{gio, glib};

use septima_engine::{ArchiveEntry, TreeNode};

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct EntryObject {
        pub entry: RefCell<ArchiveEntry>,
        pub synthetic: Cell<bool>,
        pub file_count: Cell<usize>,
        /// The rows inside this folder; `None` for a file or an empty folder.
        pub children: RefCell<Option<gio::ListStore>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for EntryObject {
        const NAME: &'static str = "SeptimaEntryObject";
        type Type = super::EntryObject;
    }

    impl ObjectImpl for EntryObject {}
}

glib::wrapper! {
    /// One row of the archive tree: a file or a folder (with its child rows),
    /// as a GObject so it can sit in a `gio::ListStore` under a
    /// `gtk::TreeListModel` and back a `Gtk.ColumnView`.
    pub struct EntryObject(ObjectSubclass<imp::EntryObject>);
}

impl EntryObject {
    /// The row for `node`, with rows for everything inside it.
    pub fn from_node(node: &TreeNode) -> Self {
        let obj: Self = glib::Object::new();
        let imp = obj.imp();
        imp.entry.replace(node.entry.clone());
        imp.synthetic.set(node.synthetic);
        imp.file_count.set(node.file_count);
        if !node.children.is_empty() {
            let store = gio::ListStore::new::<EntryObject>();
            for child in &node.children {
                store.append(&EntryObject::from_node(child));
            }
            imp.children.replace(Some(store));
        }
        obj
    }

    pub fn entry(&self) -> std::cell::Ref<'_, ArchiveEntry> {
        self.imp().entry.borrow()
    }

    /// Files inside this folder, at any depth (0 for a file).
    #[allow(dead_code)]
    pub fn file_count(&self) -> usize {
        self.imp().file_count.get()
    }

    /// The rows inside this folder, for the tree model.
    pub fn children(&self) -> Option<gio::ListStore> {
        self.imp().children.borrow().clone()
    }
}
