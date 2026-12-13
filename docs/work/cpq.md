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

### ☐ Pre-built combinations (GLB + BOM)
The CPQ's first product shows a model per combination built in CADrs ahead of time (plan's
option B); the package carries only the model.

- **Wanted:** `combinations/<key>/model.glb` and `bom.json` (part names, part numbers, materials,
  masses) for every combination of List, Checkbox and allowed-value inputs, with a cap on the count.
- **Open:** the cap (default 200); a Value input without allowed values blocks pre-building.

### ☐ Configured part properties in the package
Part numbers and descriptions set per configuration are only inside `model.cadrs`.

### ☐ Pick the Part Studio to publish
The dialog publishes the active tab if configured, else the first configured Part Studio.
