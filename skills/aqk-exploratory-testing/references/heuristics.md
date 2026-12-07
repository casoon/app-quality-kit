# Exploratory heuristics

## SFDPOT (what to cover)

| Dim | Ask / vary |
|---|---|
| **S**tructure | What is it made of? Modules, files, storage, dependencies, feature flags, installed vs. portable; which layer answers each function (real core, dev mock, fixture) |
| **F**unction | Every feature, error handling, calculations, state, interactions between features |
| **D**ata | Valid/invalid/boundary input, large/empty sets, import/export, persistence, migration, sort order, encoding (see `aqk-edge-case-testing`) |
| **P**latform | OS/browser/version, screen sizes, DPI, dark mode, locale, offline, permissions, hardware |
| **O**perations | Real-world use: first run, upgrade, undo, interruption, multi-user, long sessions, backups |
| **T**ime | Concurrency, timeouts, rapid repeats, scheduled work, time zones, ordering, waiting |

## HICCUPPS (oracles: how do I know it is wrong?)

| Oracle | Inconsistent with ... |
|---|---|
| **H**istory | the product's earlier behavior or last release |
| **I**mage | the brand/quality the company wants to project |
| **C**omparable products | similar apps or the platform's own apps |
| **C**laims | docs, help text, marketing, release notes, labels |
| **U**ser expectations | what a reasonable user would assume |
| **P**roduct | itself: same thing behaving differently in two places |
| **P**urpose | the evident purpose of the feature |
| **S**tatutes | laws, standards, accessibility and privacy rules |

Name the oracle in every bug ("expected per Product: Save in menu A and toolbar B give the same result"). No oracle, no bug: file it as a question.

## Tours (pick 4+ per run)

| Tour | Do |
|---|---|
| Landmark | Visit every main screen/feature in a realistic order |
| Money | Run the flows that carry the product's value end to end |
| Back-alley | Rarely used features, settings, advanced menus |
| Saboteur | Interrupt: cancel, close, kill network, double-submit, switch view mid-operation |
| Garbage | Invalid, huge, or odd data everywhere |
| Antisocial | Wrong order, skipped steps, back button, deep links, stale tabs (desktop: close/reopen window, Cmd/Ctrl+W) |
| All-nighter | Leave open for hours, repeat flows 100x, watch memory and state |
| Supermodel | Look only at visuals: alignment, truncation, states, themes |
| Scavenger | Find and use every piece of data/feature mentioned in docs and UI copy |

## Charter ideas for `exp-01`…`exp-05` areas

Double-submit (Saboteur+Time), view switching mid-operation (Saboteur), history/back/Escape (Antisocial), filter+sort+search combinations (Function+Data), console and frozen UI (observed throughout every session).
