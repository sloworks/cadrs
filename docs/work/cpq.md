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
