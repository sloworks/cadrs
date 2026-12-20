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


### ☐ The full viewer's package is the CPQ's plus the model
Publish product package has the two targets (`Target::Cpq`, `Target::Viewer`); the viewer one adds
only `model.cadrs`.

- **Wanted:** the viewer target also carries drawings (`drawings/<id>/drawing.pdf`, `.dxf`),
  named views (with the view's ortho height), hole circles and the properties the designer ticks;
  the CPQ target carries only the pricing properties (Price code for CPQ, Price code, Area m²,
  Length m), and `model.cadrs` is optional in the viewer one.
- **Known:** viewer spec https://claude.ai/artifact/8wW9NU2KMiue66Pr91g641; the CPQ side
  (sloworks/cadrs-cpq PR 40) refuses `target: viewer`. Today every text property goes in both.
