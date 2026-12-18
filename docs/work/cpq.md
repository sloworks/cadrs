# Configurations (#850) and CPQ product packages

The package format: [`docs/product-package.md`](../product-package.md). Code:
`cadrs_core::product_package`, `cadrs_core::prebuild` (`cadrs --prebuild`),
`cadrs_core::configuration::rules`.

### ☐ Later parts of #850
- **Wanted:** a face's Appearance column (refused when the face is gone); limits that also hold
  when a Variable is edited directly; Configure on a multi-selection adding a column each.
- **Known:** #850 marks these "Later". MCP `set_configuration` names a folder's column
  "<folder> · Suppressed"; the configuration table has no picker for it beyond the folder's menu.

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
The dialog publishes the active Part Studio or Assembly (one without a configuration as one
combination), else the first configured one.

- **Open:** a picker in the dialog for another tab.

### ☐ A configured assembly's package is not written (Markku, 2026-12-18)
Markku's assembly with a configuration writes no package; a Part Studio's does.

- **Known:** `product_package` tests prebuild a configured Assembly (flange + screw, a checkbox)
  directly and on the rebuild worker (`prebuild_job`), and both finish.
- **Open:** the cause; needs Markku's document and the message the app shows.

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
