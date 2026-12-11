desktop_conf = configuration_data()
desktop_conf.set('APP_ID', application_id)

desktop_file = i18n.merge_file(
  input: configure_file(
    input: 'io.github.oerisen.Culhalik.desktop.in.in',
    output: 'io.github.oerisen.Culhalik.desktop.in',
    configuration: desktop_conf,
  ),
  output: '@0@.desktop'.format(application_id),
  type: 'desktop',
  po_dir: '../po',
  install: true,
  install_dir: datadir / 'applications',
)

metainfo_file = i18n.merge_file(
  input: configure_file(
    input: 'io.github.oerisen.Culhalik.metainfo.xml.in.in',
    output: 'io.github.oerisen.Culhalik.metainfo.xml.in',
    configuration: desktop_conf,
  ),
  output: '@0@.metainfo.xml'.format(application_id),
  po_dir: '../po',
  install: true,
  install_dir: datadir / 'metainfo',
)

install_data(
  'io.github.oerisen.Culhalik.gschema.xml',
  install_dir: datadir / 'glib-2.0' / 'schemas',
)

install_data(
  'icons/hicolor/scalable/apps/io.github.oerisen.Culhalik.svg',
  install_dir: datadir / 'icons' / 'hicolor' / 'scalable' / 'apps',
  rename: '@0@.svg'.format(application_id),
)

install_data(
  'icons/hicolor/symbolic/apps/io.github.oerisen.Culhalik-symbolic.svg',
  install_dir: datadir / 'icons' / 'hicolor' / 'symbolic' / 'apps',
  rename: '@0@-symbolic.svg'.format(application_id),
)
