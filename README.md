git pull<p align="center">
  <img src="data/icons/hicolor/scalable/apps/io.github.oerisen.Culhalik.svg" alt="Culhalik" width="112" height="112" />
</p>

<h1 align="center">Culhalik</h1>

<p align="center">
  <strong>Modern GNOME Graphviz DOT diagram editor with live SVG preview, visual drawing assistance, and 10 locales</strong><br/>
  Rust · GTK4 · Libadwaita · GtkSourceView 5 · librsvg · Apache-2.0
</p>

<p align="center">
  <a href="README.md"><strong>English</strong></a> · <a href="docs/README.tr.md">Türkçe (TR/KKTC)</a> · <a href="docs/README.az.md">Azərbaycan</a> · <a href="docs/README.ba.md">Башҡортса</a> · <a href="docs/README.ru.md">Русский</a> · <a href="docs/README.es.md">Español</a>
</p>

## Features
- **150ms Debounced Live SVG Preview:** Renders Graphviz diagrams smoothly in the background while keeping the last valid diagram visible during typing errors.
- **Bidirectional Visual Drawing Assistance:** Click any node or edge to inspect/edit labels, shapes, and Adwaita colors via contextual popovers with atomic `Ctrl+Z` undo, plus `+` quick-connect ports.
- **GNOME HIG & Responsive Workspace:** Split view (`Editor` | `Viewer` | `Both` with `Alt+1/2/3`), ergonomic bottom DOT symbol bar, Graph Type converter (`digraph`, `graph`, `strict`, `Tree`, `DAG`), 8 Graphviz layout engines, and adaptive `< 720sp` breakpoint.
- **10 Languages / Locales (`gettext`):** Turkish (`tr`, `tr_CY`), Azerbaijani (`az`), Bashkir (`ba`), English (`en_US`, `en_GB`), German (`de`), French (`fr`), Spanish (`es`), and Russian (`ru`).
- **Built-in Help & Environment Diagnostics (`F1`):** Reports architecture, Graphviz version/plugins, Flatpak/local status, and GTK/Libadwaita versions.

## Build & Run
```bash
cargo test
cargo run
```

## Support & Voluntary Donations

**Culhalik** is completely free and open-source software (**Apache-2.0**); the project owner does not accept personal donations.

If you find this software useful and wish to support equal opportunity in education, you may voluntarily donate to either of the following organizations:

- **Çağdaş Yaşamı Destekleme Derneği (ÇYDD):** [Online Donation](https://fonzip.com/cydd/genel-bagis) · [Website (EN)](https://www.cydd.org.tr/pages/about-us-2/)
- **Darüşşafaka Society (Darüşşafaka Cemiyeti):** [Online Donation](https://www.darussafaka.org/en/donation/donation)

> When donating, please mention **`Culhalik`** in the donation note/description.

## Ownership & Authorship
- **Project Owner, Concept, Architectural Direction & Maintenance:** [İbrahim Özgür ERİŞEN](https://github.com/oerisen)
- **Code Author:** Gemini / Antigravity (Google) — authored under the architectural direction and supervision of the project owner.

## Contributing & License
See [`CONTRIBUTING.md`](CONTRIBUTING.md) for contribution and localization guidelines. Licensed under **Apache License 2.0** — see [`LICENSE`](LICENSE) and the multilingual [`NOTICE`](NOTICE) file.
