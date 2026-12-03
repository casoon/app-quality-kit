# aqk-data-integrity-testing Checklist

- [ ] `data-01` `real-backend` Created records retain exact field values after full application restart
- [ ] `data-02` Edited fields update consistently across list, detail, and summary views
- [ ] `data-03` Deleted records are removed cleanly without breaking dependent references
- [ ] `data-04` Duplicate or conflicting operations do not silently overwrite data
- [ ] `data-05` Import/export round-trips preserve encoding, dates, and numeric precision
