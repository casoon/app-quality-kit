# aqk-edge-case-testing Checklist

- [ ] `edge-01` Empty required fields and whitespace-only inputs are rejected cleanly
- [ ] `edge-02` Very long strings, Unicode, emoji, and special characters render without breaking layout
- [ ] `edge-03` Boundary dates, zero/negative numbers, and extreme values are validated properly
- [ ] `edge-04` Zero-item, single-item, and large-list states behave without lag or overflow
- [ ] `edge-05` Canceling mid-flow leaves no partial or orphaned records behind
- [ ] `edge-06` Each input has equivalence classes and boundary values derived and tested (min-1, min, min+1, max-1, max, max+1)
- [ ] `edge-07` Rule-driven behavior matches a decision table covering every condition combination
- [ ] `edge-08` State transitions (valid and invalid) behave per the state model, including repeated and out-of-order actions
- [ ] `edge-09` Time zones, DST changes, leap days, month ends, and locale formats are handled consistently
- [ ] `edge-10` Special text survives the full round trip (input, storage, reload, search, export/import) unchanged
