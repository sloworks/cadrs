# Configuration rules (#850)

A Part Studio's configuration has no rule objects. Conditional drives are written today as
expressions in cells and fields (`cond ? a : b`) and with **Suppress by variable**; what is
missing is restrictions that depend on other inputs, and one place that lists the conditions.

## Wanted

An ordered list of named rules on `Configuration` (`rules: Vec<ConfigRule>`, serde default
empty), each with an **enabled** switch, a **condition** and an **effect**:

- Conditions: always; an input or `#name` compared with an expression (`=`, `≠`, `<`, `≤`, `>`,
  `≥`, numerically, so 1 cm = 10 mm); a feature suppressed or not; all of, any of, not.
- Effects: drive an input or column to an expression; drive a feature's suppression; restrict an
  input to a range (ends included); restrict an input to allowed values. A restriction may be
  marked to hold on direct Variable edits too.

Rules run in order when a configuration is shown or an instance's set, each condition seeing the
earlier drives; all matched restrictions apply to the final values (with the input's own
`ValueLimits`). A value that breaks one is refused and nothing changes, with the rule's name in
the message. A rule change is refused if the shown configuration, any List row or any instance
breaks it.

UI: a **Rules** section at the bottom of the Configuration panel: one row a rule (✓ enabled,
name, "if … then …" as text, drag to reorder, × to delete), a + Rule button opening a small
dialog (condition builder: input, operator, value; effect: drive / range / allowed). MCP:
`get_configuration` lists `rules`, `set_configuration` takes them.

## Done when

- A core test: a rule "Material = Aluminium → Thickness in 3 mm; 5 mm" refuses Aluminium with
  4 mm and accepts it with 5 mm, and the configuration stays as it was after the refusal.
- A core test: a rule change that a List row breaks is refused.
- An MCP round trip of `rules` through `set_configuration` and `get_configuration`.

## Known

- Built (2026-12-14): `ConfigRule { name, enabled, when: Option<Condition>, then: Effect }` on
  `Configuration::rules`; `Effect::Limit` (a `ValueLimits`) and `Effect::Rows`; one condition
  (an input compared with a value). Checked by `Configuration::rule_problem` in
  `SetActiveConfiguration`, `SetInstanceConfiguration`, `InsertInstance`, `follow_value_edits`,
  `ConnectValue`, assembly columns (`assembly_targets::set_input`) and on a rule change
  (`limits_broken`). Typed and shown as text (`parse_rule`, `rule_text`); MCP carries the text.
  Rules naming a removed input are dropped.

- The single-input limits (`ValueLimits` on `InputKind::Value`) are the restriction such a
  rule's effect would add; the check lives in `ConfigInput::check_value` and
  `limits_broken` (`cadrs_core/src/configuration.rs`), which a rule pass would extend.
- Expressions are evaluated by `cadrs_sketch::units`; conditions can reuse its comparison
  operators.
- A renamed input or column must be renamed in rule expressions too (`rename_in`, #849).
- Estimate (2026-12-13): model and evaluation 2-3 days, panel UI 2-3 days, MCP and tests 1 day.

## Open

- Whether a rule's effect may drive a value the person typed (default: a drive wins and the
  panel shows the field read-only with the rule's name as its tooltip).
