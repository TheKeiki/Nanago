//! A drag-out content provider that stages its files only when the receiver
//! asks for them (at drop), not when the drag begins.
//!
//! Staging means extracting the dragged entries from the archive, which can
//! take seconds. Doing that while the drag starts froze the window long enough
//! that people released the button thinking nothing was happening. Here the
//! drag starts at once and the extraction runs when the drop target requests
//! the data — whichever file manager or app it is.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, gio, glib};

/// A timestamped trace line for drag-and-drop, printed only when the app runs
/// with `NANAGO_DEBUG` set (see the drag handlers in `archive_view`).
pub fn log(message: &str) {
    if std::env::var_os("NANAGO_DEBUG").is_some() {
        let seconds = glib::monotonic_time() as f64 / 1_000_000.0;
        eprintln!("[dnd {:9.3}] {message}", seconds % 100_000.0);
    }
}

/// With `NANAGO_DEBUG=trace`, print who is asking for the dragged files.
fn log_backtrace() {
    if std::env::var("NANAGO_DEBUG").is_ok_and(|v| v == "trace") {
        eprintln!("{}", std::backtrace::Backtrace::force_capture());
    }
}

/// Requests for the files that arrive this soon after the provider was created
/// (the drag starting) are refused: GTK itself asks once, inside the same
/// event, which would extract everything before the pointer has even left the
/// window. No drop target can really ask within this time, since the pointer
/// first has to reach it.
const EARLY_REQUEST_GRACE_US: i64 = 80_000;

/// Extracts the dragged entries and returns the staged paths, or `None` (the
/// callee reports the reason to the user) if that failed.
type StageFn = Box<dyn Fn() -> Option<Vec<PathBuf>>>;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct LazyFiles {
        pub stage: RefCell<Option<StageFn>>,
        /// The result of the first staging, reused if the data is asked for
        /// again (several formats, or a retry) so nothing is extracted twice.
        pub staged: RefCell<Option<Vec<PathBuf>>>,
        /// When the provider was created (`glib::monotonic_time`, µs).
        pub created: Cell<i64>,
        /// Requests this soon after `created` are refused (see
        /// [`EARLY_REQUEST_GRACE_US`]).
        pub grace_us: Cell<i64>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for LazyFiles {
        const NAME: &'static str = "NanagoLazyFiles";
        type Type = super::LazyFiles;
        type ParentType = gdk::ContentProvider;
    }

    impl ObjectImpl for LazyFiles {}

    impl ContentProviderImpl for LazyFiles {
        fn formats(&self) -> gdk::ContentFormats {
            gdk::ContentFormats::for_type(gdk::FileList::static_type())
        }

        fn value(&self, type_: glib::Type) -> Result<glib::Value, glib::Error> {
            if type_ != gdk::FileList::static_type() {
                return Err(glib::Error::new(
                    gio::IOErrorEnum::NotSupported,
                    "Only a list of files can be dragged out of an archive",
                ));
            }
            if self.staged.borrow().is_none() {
                let age = glib::monotonic_time() - self.created.get();
                if age < self.grace_us.get() {
                    log(&format!("provider: ignored early request ({age} µs after the drag started)"));
                    return Err(glib::Error::new(
                        gio::IOErrorEnum::Failed,
                        "The dragged files are not ready yet",
                    ));
                }
                log("provider: data requested, staging now");
                log_backtrace();
                let staged = self.stage.borrow().as_ref().and_then(|stage| stage());
                log(&format!("provider: staged {:?}", staged));
                self.staged.replace(staged);
            }
            let staged = self.staged.borrow();
            let Some(paths) = staged.as_ref() else {
                return Err(glib::Error::new(
                    gio::IOErrorEnum::Failed,
                    "Couldn't stage the dragged entries",
                ));
            };
            let files: Vec<gio::File> = paths.iter().map(gio::File::for_path).collect();
            Ok(gdk::FileList::from_array(&files).to_value())
        }
    }
}

glib::wrapper! {
    pub struct LazyFiles(ObjectSubclass<imp::LazyFiles>) @extends gdk::ContentProvider;
}

impl LazyFiles {
    pub fn new<F: Fn() -> Option<Vec<PathBuf>> + 'static>(stage: F) -> Self {
        let provider: Self = glib::Object::new();
        provider.imp().stage.replace(Some(Box::new(stage)));
        provider.imp().created.set(glib::monotonic_time());
        provider.imp().grace_us.set(EARLY_REQUEST_GRACE_US);
        provider
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn stages_once_on_first_request_and_reuses_the_result() {
        let calls = Rc::new(Cell::new(0));
        let seen = calls.clone();
        let provider = LazyFiles::new(move || {
            seen.set(seen.get() + 1);
            Some(vec![PathBuf::from("/tmp/a"), PathBuf::from("/tmp/b")])
        });
        provider.imp().grace_us.set(0);
        // Creating the provider (the drag starting) extracts nothing.
        assert_eq!(calls.get(), 0);

        let value = provider.value(gdk::FileList::static_type()).expect("file list");
        let list = value.get::<gdk::FileList>().unwrap();
        assert_eq!(list.files().len(), 2);
        let _ = provider.value(gdk::FileList::static_type()).expect("again");
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn a_failed_staging_is_an_error() {
        let provider = LazyFiles::new(|| None);
        provider.imp().grace_us.set(0);
        assert!(provider.value(gdk::FileList::static_type()).is_err());
    }

    #[test]
    fn a_request_right_after_the_drag_starts_is_refused_without_staging() {
        let calls = Rc::new(Cell::new(0));
        let seen = calls.clone();
        let provider = LazyFiles::new(move || {
            seen.set(seen.get() + 1);
            Some(vec![PathBuf::from("/tmp/a")])
        });
        assert!(provider.value(gdk::FileList::static_type()).is_err());
        assert_eq!(calls.get(), 0);

        // Once the grace has passed, the same provider serves the files.
        provider.imp().created.set(glib::monotonic_time() - 1_000_000);
        assert!(provider.value(gdk::FileList::static_type()).is_ok());
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn other_types_are_refused() {
        let provider = LazyFiles::new(|| Some(Vec::new()));
        assert!(provider.value(String::static_type()).is_err());
    }
}
