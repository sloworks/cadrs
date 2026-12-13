# Product packages (`.cadrs-product`)

A product package publishes one configured Part Studio for a CPQ (configure, price, quote) tool.
The CPQ side reads it without CADrs: a ZIP holding JSON, the model and a picture.
The document menu's **Publish product package…** writes it
(`crates/cadrs_core/src/product_package.rs`).

## Contents

| Entry | What it is |
|---|---|
| `product.json` | The manifest below. |
| `model.cadrs` | The whole document as a native `.cadrs` package (Export document… writes the same). |
| `preview.png` | The document's thumbnail, when it has one. |

## `product.json`, version 1

```json
{
  "format": "cadrs-product",
  "version": 1,
  "name": "Table",
  "generator": "CADrs 0.1.0",
  "document": { "id": "3f2a…", "name": "Tables" },
  "studio": { "id": "9b1c…", "name": "Table" },
  "inputs": [
    { "id": "a1…", "name": "Top", "type": "list",
      "options": [ { "id": "r1…", "name": "Oak" }, { "id": "r2…", "name": "Birch" } ],
      "default": "r1…" },
    { "id": "a2…", "name": "Length", "type": "value", "unit": "mm", "default": 1200.0,
      "limits": { "min": null, "max": null, "allowed": [] } },
    { "id": "a3…", "name": "Shelf", "type": "checkbox", "default": true }
  ],
  "rules": []
}
```

- `inputs` are the Part Studio's configuration inputs in the Configuration panel's order. Their
  ids stay the same when the product is published again, so a CPQ can keep prices and saved
  quotes keyed on them.
- `type` is `list` (one of `options`, `default` is an option's id), `checkbox` or `value`.
- A `value`'s `unit` is `mm`, `deg`, or empty for a plain number. `limits`: `min` and `max` are
  `null` for no limit; a non-empty `allowed` is the only values accepted. Version 1 writes no
  limits yet: they come with value limits in configurations (netrondev/cadrs#850).
- `rules` is always empty in version 1; its format is set when configuration rules exist
  (netrondev/cadrs#850).
- A reader refuses a `version` above the one it knows. Fields added later are optional, so a
  version 1 reader ignores what it does not know.
