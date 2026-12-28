use std::cell::{Cell, Ref, RefCell};
use std::cmp::Ordering;

use gtk::subclass::prelude::*;
use gtk::{gio, glib};

use septima_engine::{ArchiveEntry, TreeNode};

use crate::archive_view::type_label;
use crate::charset;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct EntryObject {
        pub entry: RefCell<ArchiveEntry>,
        pub synthetic: Cell<bool>,
        pub file_count: Cell<usize>,
        /// The rows inside this folder; `None` for a file or an empty folder.
        pub children: RefCell<Option<gio::ListStore>>,
        /// Sort keys, worked out the first time the rows are compared: sorting
        /// a big archive compares each row many times. The name key depends
        /// on the charset, so it remembers which one it was made for.
        pub name_key: RefCell<Option<(String, glib::FilenameCollationKey)>>,
        pub type_key: RefCell<Option<glib::CollationKey>>,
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

    /// Order two rows by name under charset `code`: the name as shown, in the
    /// natural order of file managers (digits by value, case ignored).
    pub fn cmp_name(&self, other: &Self, code: &str) -> Ordering {
        self.name_key(code).cmp(&other.name_key(code))
    }

    /// Order two rows by the text of their Type column.
    pub fn cmp_type(&self, other: &Self) -> Ordering {
        self.type_key().cmp(&other.type_key())
    }

    fn name_key(&self, code: &str) -> Ref<'_, glib::FilenameCollationKey> {
        let imp = self.imp();
        let fresh = matches!(&*imp.name_key.borrow(), Some((made_for, _)) if made_for == code);
        if !fresh {
            let name = charset::decode_key(septima_engine::name_of(&self.entry().path), code);
            imp.name_key.replace(Some((code.to_owned(), glib::FilenameCollationKey::from(&name))));
        }
        Ref::map(imp.name_key.borrow(), |key| &key.as_ref().expect("just filled").1)
    }

    fn type_key(&self) -> Ref<'_, glib::CollationKey> {
        let imp = self.imp();
        if imp.type_key.borrow().is_none() {
            let label = type_label(&self.entry());
            imp.type_key.replace(Some(glib::CollationKey::from(&label)));
        }
        Ref::map(imp.type_key.borrow(), |key| key.as_ref().expect("just filled"))
    }

    /// The rows inside this folder, for the tree model.
    pub fn children(&self) -> Option<gio::ListStore> {
        self.imp().children.borrow().clone()
    }
}
