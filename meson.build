project(
  'culhalik',
  'rust',
  version: '0.1.6',
  meson_version: '>= 1.0.0',
  license: 'Apache-2.0',
)

i18n = import('i18n')
gnome = import('gnome')

base_id = 'io.github.oerisen.Culhalik'
if get_option('profile') == 'development'
  application_id = '@0@.Devel'.format(base_id)
  rust_target = 'debug'
else
  application_id = base_id
  rust_target = 'release'
endif

prefix = get_option('prefix')
bindir = prefix / get_option('bindir')
datadir = prefix / get_option('datadir')
localedir = prefix / get_option('localedir')

cargo = find_program('cargo', required: true)

cargo_cmd = 'CULHALIK_LOCALEDIR="$1" CULHALIK_APP_ID="$2" "$3" build --manifest-path "$4" --target-dir "$5"'
if get_option('profile') != 'development'
  cargo_cmd += ' --release'
endif
if get_option('gnome_50')
  cargo_cmd += ' --features gnome_50'
endif
cargo_cmd += ' && cp "$6" "$7"'

custom_target(
  'cargo-build',
  build_by_default: true,
  build_always_stale: true,
  output: meson.project_name(),
  console: true,
  install: true,
  install_dir: bindir,
  command: [
    'sh', '-c', cargo_cmd, '--',
    localedir,
    application_id,
    cargo.full_path(),
    meson.project_source_root() / 'Cargo.toml',
    meson.project_build_root() / 'target',
    meson.project_build_root() / 'target' / rust_target / meson.project_name(),
    '@OUTPUT@',
  ],
)

subdir('data')
subdir('po')

gnome.post_install(
  glib_compile_schemas: true,
  gtk_update_icon_cache: true,
  update_desktop_database: true,
)
