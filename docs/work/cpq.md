# CPQ (product packages for configure, price, quote)

The format: [`docs/product-package.md`](../product-package.md). Code:
`cadrs_core::product_package`, the dialog in `cadrs_app/src/native_document.rs`.

### ☐ Value limits and allowed values in the package
`limits` is always empty: configurations have no limits yet.

- **Wanted:** `product_package::limits` returns a Value input's min, max and allowed values.
- **Done when:** `product_package` tests assert limits set on an input reach `product.json`.
- **Known:** waits on value limits in configurations (netrondev/cadrs#850, another thread).

### ☐ Rules in the package
`rules` is always empty.

- **Wanted:** the configuration's rules (#850's ordered, named conditions and effects) as JSON.
- **Open:** the JSON shape, set when #850's rules exist.

### ☐ Pre-building takes as long as every rebuild together
Publishing rebuilds and meshes each combination in turn on the rebuild worker; no time measured
on a real product yet.

- **Known:** cap 200 combinations (`MAX_COMBINATIONS`); a Value input without allowed values is
  pre-built at its default only. A studio with instances builds its instances in their own
  default configurations (`generate`, no `child_of`).
- **Open:** whether to pre-build only some combinations, or cache them between publishes.

### ☐ Pick the Part Studio to publish
The dialog publishes the active tab if configured, else the first configured Part Studio.

### ☐ Viewer data in the product package
The CADrs viewer (sloworks/cadrs-cpq `docs/viewer.md`) opens `.cadrs-product` files, but the
package has no part ids, part properties or views, so the tree shows node names and BOM rows
match parts by name.

- **Wanted:** the optional viewer fields of sloworks/cadrs-cpq `docs/viewer.md`: `extras.partId`
  on each GLB part node (same id across combinations for the same part), `parts` with properties
  per part id (internal properties left out), `parts` on each BOM row, `namedViews`, a `label` per
  combination, `explode` steps, `circles` measure hints, and `drawings` (PDF or DXF, both of which the viewer opens) in the ZIP.
- **Done when:** `product_package` tests assert each field reaches `product.json` and the GLB.
- **Known:** lengths in metres, model coordinates, as the GLB. The designer picks which
  combinations go in at export (Markku, 2026-12-13). The viewer opens files without these fields.
- **Open:** where internal properties are marked in CADrs.

### ☐ Price code for CPQ and Area m² per part in the package
The CPQ prices a BOM row by its parts' "Price code for CPQ" property, else by part number, but the
package carries no part properties, so every part number needs its own price line.

- **Wanted:** for each part, the pre-build copies a custom "Price code for CPQ" property into the
  package's `parts` properties as read for that combination (a combined value such as
  `TOP-{Material}` written resolved), and writes "Area m²" (per part, m²) for parts priced per m².
  The manufacturing BOM gets no price columns.
- **Done when:** a `product_package` test with a combined Price code for CPQ asserts the resolved value
  and an Area m² reach each part's `properties`.
- **Known:** Markku, 2026-12-14: price codes are part properties named "Price code for CPQ", not
  BOM columns; the CPQ still reads the older name "Price code" when it is missing or empty, so
  older packages work. The CPQ reads `parts.<id>.properties` "Price code for CPQ" and "Area m²" (plain or `{value, unit}`) for the row
  listing that part id, else the row's cells, else the part number (sloworks/cadrs-cpq
  `docs/package-format.md`). Combined values resolve through `properties::text`. Needs the
  `parts` map and row part ids of the viewer entry above.
- **Open:** which faces make the area (default: the largest planar face, one side); whether
  Price code for CPQ counts as internal for standalone viewer files (default: kept). The CPQ reads
  `combinations/<key>/bom.json`, the package writes each combination's `bom` inline: one of the
  two moves (default: the CPQ reads the inline one, as it adapts to CADrs's format).
