# aqk-regression-testing Checklist

- [ ] `reg-01` Test fixtures reset cleanly before the regression suite begins
- [ ] `reg-02` All automated scenario assertions pass without weakened conditions
- [ ] `reg-03` Visual baselines match within configured tolerance or intentional diffs are reviewed
- [ ] `reg-04` Previously closed findings remain fixed on the current commit
- [ ] `reg-05` Run metadata records git commit and exact tool versions
