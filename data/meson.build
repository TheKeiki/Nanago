# Blueprint → .ui (Work Area B1)
blueprints = custom_target(
  'blueprints',
  input: files(
    'ui/window.blp',
    'ui/archive_view.blp',
    'ui/progress_row.blp',
    'ui/create_dialog.blp',
    'ui/hash_dialog.blp',
  ),
  output: [
    'window.ui',
    'archive_view.ui',
    'progress_row.ui',
    'create_dialog.ui',
    'hash_dialog.ui',
  ],
  command: [
    blueprint_compiler,
    'batch-compile',
    '@OUTDIR@',
    meson.current_source_dir() / 'ui',
    '@INPUT@',
  ],
)

# --- AppStream metainfo (D4) ---
metainfo_conf = configuration_data()
metainfo_conf.set('app-id', application_id)
metainfo_in = configure_file(
  input: 'io.github.TheKeiki.Nanago.metainfo.xml.in.in',
  output: application_id + '.metainfo.xml.in',
  configuration: metainfo_conf,
)
metainfo_file = i18n.merge_file(
  input: metainfo_in,
  output: application_id + '.metainfo.xml',
  po_dir: '../po',
  install: true,
  install_dir: datadir / 'metainfo',
)
if appstreamcli.found()
  test(
    'validate-metainfo',
    appstreamcli,
    args: ['validate', '--no-net', '--explain', metainfo_file.full_path()],
    depends: metainfo_file,
  )
endif

# The About window reads the same metainfo (name, links, release notes) from
# the gresource under a fixed name, whatever the profile's app id is.
metainfo_resource = custom_target(
  'metainfo-resource',
  input: metainfo_file,
  output: 'metainfo.xml',
  command: ['cp', '@INPUT@', '@OUTPUT@'],
)

# Bundle the gresource (window.ui and metainfo.xml from the build dir,
# style.css from the source dir) and install it to pkgdatadir; the app loads
# it at runtime.
gresources = gnome.compile_resources(
  'nanago',
  'resources.gresource.xml',
  gresource_bundle: true,
  dependencies: [blueprints, metainfo_resource],
  source_dir: [meson.current_build_dir(), meson.current_source_dir()],
  install: true,
  install_dir: pkgdatadir,
)

# --- Desktop entry (app id substituted, then translations merged) ---
desktop_conf = configuration_data()
desktop_conf.set('app-id', application_id)
# A development build sits next to the release in the app grid; name it so.
desktop_conf.set('name', profile == 'development' ? 'Nanago (Devel)' : 'Nanago')
desktop_in = configure_file(
  input: 'io.github.TheKeiki.Nanago.desktop.in.in',
  output: application_id + '.desktop.in',
  configuration: desktop_conf,
)
desktop_file = i18n.merge_file(
  input: desktop_in,
  output: application_id + '.desktop',
  type: 'desktop',
  po_dir: '../po',
  install: true,
  install_dir: datadir / 'applications',
)
if desktop_file_validate.found()
  test(
    'validate-desktop',
    desktop_file_validate,
    args: [desktop_file.full_path()],
    depends: desktop_file,
  )
endif

# --- App icon (installed under the app id so AppStream + the shell find it) ---
# Development builds get the grey, striped variant.
app_icon = profile == 'development' ? 'io.github.TheKeiki.Nanago.Devel.svg' : 'io.github.TheKeiki.Nanago.svg'
install_data(
  'icons/hicolor/scalable/apps' / app_icon,
  install_dir: datadir / 'icons' / 'hicolor' / 'scalable' / 'apps',
  rename: application_id + '.svg',
)

# --- Files (Nautilus) right-click menu ---
# A nautilus-python extension. With a system prefix it is picked up by every
# user; with a user prefix (~/.local) by that user. A Flatpak can't install
# it into the host's Files, so it travels inside the app (/app/share/...) and
# is copied out by hand (the app shows how).
install_data(
  'nautilus/nanago_nautilus.py',
  install_dir: datadir / 'nautilus-python' / 'extensions',
)

# --- GSettings schema (no keys yet; see the file) ---
gschema_conf = configuration_data()
gschema_conf.set('app-id', application_id)
gschema_conf.set('gschema-path', gschema_path)
configure_file(
  input: 'io.github.TheKeiki.Nanago.gschema.xml.in',
  output: application_id + '.gschema.xml',
  configuration: gschema_conf,
  install: true,
  install_dir: datadir / 'glib-2.0' / 'schemas',
)
test(
  'validate-gschema',
  glib_compile_schemas,
  args: ['--strict', '--dry-run', meson.current_build_dir()],
)
