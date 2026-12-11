# Contributing to Culhalik

Thank you for considering contributing to **Culhalik**! This repository is licensed under **Apache License 2.0**.

## 1. License & `NOTICE` Preservation
- All contributions submitted to this repository are licensed under **Apache-2.0**.
- The root [`NOTICE`](NOTICE) file contains ownership, authorship, and voluntary educational donation notices (ÇYDD & Darüşşafaka) in multiple languages and must be preserved intact.

## 2. Priority Localization Languages (`gettext`)
Culhalik uses `gettext` (`.po` / `.mo` catalogs in `po/`). Priority languages for new features and UI strings:
1. **Turkish** (`tr`, `tr_CY`), **Azerbaijani** (`az`), and **Bashkir** (`ba`)
2. **English** (`en_US`, `en_GB`)
3. **Russian** (`ru`)
4. **Spanish** (`es`)
*(Existing `de` and `fr` catalogs are also maintained.)*

## 3. Build & Test
```bash
cargo test
cargo clippy --all-targets
```
