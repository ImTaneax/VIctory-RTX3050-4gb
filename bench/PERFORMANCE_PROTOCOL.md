# Reproducible performance gate

The old med.sh is a quick diagnostic, not a sustained FPS measurement: it takes
the last N host samples and filters values <=1 and >=29. Use title-origin raw
frame intervals instead (existing VICTORY_FRAME_TRACE=1 switch in frame.rs).
The trace is opt-in and may have overhead; use identical logging for both sides.

1. Work locally on the actual current runtime worktree. Identify executable
   SHA-256, full commit, settings, driver and hardware; preserve saves and
   unrelated work. Do not fetch or distribute game files. Set the trace switch
   through the existing launch wrapper and verify that it survives environment
   filtering. Keep FG off and verify the actual runtime log.
2. Select a fixed seed/save, route, time of day, graphics and resolution. Warm
   the cache beforehand. Use a five-minute or longer uninterrupted walking
   route and a separate driving/interior scenario. Record the line bounds
   before/after gameplay (not menu or loading); include every stall inside
   that range, including >2 s. A crash/abort must remain recorded, even if the
   trace is short. No cherry-picking. Repeat at least three matched runs.
3. Copy the metadata example into the ignored local output directory. Replace
   placeholders with confirmed values; unknowns remain unknown/null and do
   not qualify as sustained evidence. Capture RAM/VRAM/CPU/GPU metrics with
   the existing local monitoring tools or mark null. Do not include personal
   paths, raw logs, account IDs, or secrets in any published summary.
4. From repository root (Python 3.10+):
   python bench/performance_ledger.py --log <local-log> --metadata <local-json> --binary <tested-exe>
   For a matched comparison add --baseline <previous-local-history-json>.
5. Each run produces a content-addressed JSON record in
   bench/performance-local/history and updates local PERFORMANCE_STATUS.md.
   Reports are local; the checked-in status remains deliberately conservative.
   Inspect and publish only approved aggregate measurements.
6. Average = frames / elapsed time; lows = inverse mean of slowest ceil(1% or
   0.1%) frame intervals. Time above a threshold is time-weighted; 10-second
   windows count frame completions, including empty windows during stalls.
   Final incomplete window excluded from window statistics only.
7. A sustained threshold requires >=300 seconds, completed run, visual pass,
   verified warm cache, FG off, known matching conditions, all full 10-second
   windows and 1% low at/above threshold, and >=95% of observed time at/above
   threshold. This is a conservative local criterion, not universal stability.
   Require repeat runs before a public sustained-performance claim.
8. Regression comparison rejects mismatched scenario, save/route, hardware,
   driver, settings, FG, cache, launch method and incomplete tests. A 5%
   regression in average/1% low/worst window or p99 frame time triggers review,
   not an automatic claim of statistical significance.

Next local integration: wire the existing benchmark runner's success/failure
path to call the ledger automatically, preserve capture metadata, and import
older available raw traces. Host FPS summaries can only establish their
reported window statistics, never reconstructed per-frame lows. A separate
launcher comparison may be informative but is not a like-for-like runtime A/B.
No live game runs were performed by this tooling change.
