# Severity matrix

Shared AQK reference (identical copy in each skill that needs it). Data values: `critical`, `major`, `minor`, `improvement`. Human-facing display maps them to P0–P3.

## Decision rule

Pick the highest row whose condition holds, then adjust by **reach** (how many users/paths) and **workaround** (is there an obvious one?). Go one step down if a simple workaround exists and the path is rare; never downgrade data loss or security issues.

| Severity | Display | Defect type (examples) |
|---|---|---|
| `critical` | P0 | Data loss or corruption; crash/hang on a primary flow; security or privacy exposure (PII, secrets, auth bypass); a core task is impossible for a whole user group (e.g. keyboard-only or screen-reader users cannot sign in); release or install blocked |
| `major` | P1 | Core feature works wrongly or only with a hard workaround; wrong results shown as correct; duplicate/orphaned records; UI freeze > 5 s; a WCAG A/AA failure that blocks a task step; regression of a fixed critical |
| `minor` | P2 | Secondary feature wrong; cosmetic defect with real effect (clipped text, misaligned control); recoverable error with poor message; WCAG AA failure with easy workaround (e.g. low contrast on non-essential text); performance over threshold but usable |
| `improvement` | P3 | Polish, wording, consistency, best-practice or AAA suggestion, performance headroom; no user task affected |

## axe-core impact mapping

axe reports `critical`, `serious`, `moderate`, `minor`. Use as the starting point, then apply the decision rule (context can raise or lower by one step):

| axe impact | AQK severity | Raise one level when | Lower one level when |
|---|---|---|---|
| `critical` | `critical` | – | Element is not reachable in normal use (e.g. hidden debug view) |
| `serious` | `major` | The element is part of a primary flow or blocks the task | Decorative or secondary content; easy workaround exists |
| `moderate` | `minor` | Occurs on every page (template-level); only for apps with several navigable views, not single-window apps | Single rarely visited page |
| `minor` | `improvement` | – | – |

Record the original axe `impact` and rule id in the finding description so the mapping stays auditable. Automated results never replace the manual checks; axe finds only a minority of WCAG issues.

## Per-skill quick map

- Exploratory/edge: data loss, duplicate records, crashes → critical/major; wrong filter/sort result → major; stale display that self-heals → minor; console noise only → improvement.
- Accessibility: task blocked for AT/keyboard users → critical; missing name/label/focus indicator on a core control → major; contrast/target size on secondary UI → minor; AAA/best practice → improvement.
- Performance: "poor" band on a primary flow → major; "needs improvement" band → minor; hang > 10 s, or a leak ending in crash/OOM → critical (thresholds in `performance-review` PROCEDURE.md).
