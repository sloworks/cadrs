# Configurations (#850) and CPQ product packages

The package format: [`docs/product-package.md`](../product-package.md). Code:
`cadrs_core::product_package`, `cadrs_core::prebuild` (`cadrs --prebuild`),
`cadrs_core::configuration::rules`.

### ☐ A feature folder can't be suppressed by one configuration column
Suppressing a folder of ten features takes ten Suppressed columns (#850, #851).

- **Wanted:** `ParamTarget::FolderSuppressed { folder }`: a row suppresses every feature of the
  folder; **Configure suppression** in a folder's menu.
- **Done when:** a configuration test suppresses a folder of two features in one row and both
  build again in the other.
- **Known:** folders are `ElementKind::PartStudio::folders` (`FeatureFolder::features`);
  `is_bound`, `bind`, `unbind` and `current` in `configuration.rs` see the features only, so
  they need the folders too. A bound column sets `suppress_by` on each feature.

### ☐ Later parts of #850
- **Wanted:** a face's Appearance column (refused when the face is gone); limits that also hold
  when a Variable is edited directly; Configure on a multi-selection adding a column each.
- **Known:** #850 marks these "Later".

### ☐ Rules only restrict
A rule keeps an input to values; it can't drive a value or a suppression.

- **Known:** drives are expressions in cells (`cond ? a : b`) and Suppress by variable, as #850
  says. The package's `rules` hold restrictions only.
- **Open:** whether a rules list that drives is wanted (#850: "if expressions in cells prove not
  enough").

### ☐ Pre-building takes as long as every rebuild together
Publishing rebuilds and meshes each combination in turn on the rebuild worker; no time measured
on a real product yet.

- **Known:** cap 200 combinations (`MAX_COMBINATIONS`). A Value input with neither allowed values
  nor a whole-number range is pre-built at its default only.
- **Open:** whether to pre-build only some combinations (Markku, 2026-12-13: the designer picks
  which go in at export), or cache them between publishes.

### ☐ Pick the tab to publish
The dialog publishes the active tab if configured, else the first configured one.

### ☐ Two pre-build outputs
Publish product package writes each combination's BOM inline in `product.json`;
`cadrs --prebuild` writes `<key>/model.glb`, `<key>/bom.json` and `manifest.json` with keys of
option indices.

- **Wanted:** one shape the CPQ reads.
- **Known:** the CPQ viewer reads both (sloworks/cadrs-cpq `docs/viewer.md`).

### ☐ Viewer data still missing from the package
Part ids, part properties, row part ids and exploded views are in; `namedViews`, a `label` per
combination, `circles` measure hints and `drawings` are not (sloworks/cadrs-cpq
`docs/viewer.md`).

- **Done when:** `product_package` tests assert each field reaches `product.json`.
- **Open:** where internal properties are marked in CADrs (default: every text property goes).

### ☐ Area m² per part in the package
The CPQ prices parts per m² by an "Area m²" property, which the package does not write.

- **Wanted:** "Area m²" in each part's `properties` for parts priced per m².
- **Known:** Price code for CPQ already goes, resolved per combination (Markku, 2026-12-14: price
  codes are part properties named "Price code for CPQ", not BOM columns).
- **Open:** which faces make the area (default: the largest planar face, one side).
