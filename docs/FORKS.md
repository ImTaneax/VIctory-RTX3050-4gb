# What the linked forks have and we do not (inventory 2026-11-30)

Source files under `crates/victory-gpu/src` and `crates/victory-hle/src` that a fork has and this
branch (memlayer) lacks. Our tree is a snapshot of trustno1-coder/VIctory-NVIDIA (`origin`) of
2026-11-28 plus our changes; `origin` has moved on since. Regenerate with the loop in the nightlog
entry of 03:10 (30.11.).

## Picked, in order

| What | From | Why for us | State |
|---|---|---|---|
| `ahead.rs`: buffers of 64 KiB made ahead on a low-priority thread (`VICTORY_BUFFERS_AHEAD`) | origin | the title makes thousands of buffers when a scene starts or streams in, ~0.8 ms each on threads the frame waits for (2.8 s in one frame there); our walking runs fall to 3-4 fps in new areas | next |
| `host/menu.rs` + `host/font.rs`: F1 settings menu (save, restart, preload/clear shaders) | origin, tuff, miranda, mandy, asda, unified | user asked for F1 | planned |
| F3 panel in release builds (`host/panel.rs` is diagnostics-only here) | ours | user asked for F3 | planned |

## Looked at, not for now

- `facewatch.rs` (origin): diagnostics of face programs' writes, fixes nothing by itself; useful if faces stay wrong.
- `host/lazy.rs` (origin): fewer compares of big card copies; our compare after the lists is ~2 ms a frame (`VICTORY_GPU_SPLIT`).
- `host/two_queues.rs` / `host/engines.rs` (async compute; tuff): ported on branch `async-port`, device resets on this card.
- `host/upq.rs` (origin, miranda, asda, revictory): buffer uploads over a copy queue into private VRAM; VRAM is full on 4 GB.
- `indirect/merge.rs` (tuff, miranda, mandy, asda): indirect batching; our `VICTORY_INDIRECT_BATCH=2` A/B was neutral.
- xmem: its own memory layer (`port_heap.rs`, `um.rs`, tiles), not compatible with our base.
- revictory `overlay/*`: its own overlay UI; RX 9070 XT / 64 GB oriented.

## Per fork (files we lack)

- origin / tn1: ahead, alias_rt, barstat, cardmeter, compilemem, descriptor/slots, dxr, facewatch, fetchmem, gpudetile, heap_hooks, heap_marks, hlsl, host/{bus, fill_wait, font, frame_log, gaps, lazy, membench, menu, pacing, recycle, two_queues, uav_pool, upq}, hot, ...
- tuff: heap_marks, host/{engines, font, menu, modmenu, two_queues}, indirect/merge, mirror, pipeline/pieces, stacksample, hle trainer
- ITzNomadic / rx580: bindless, hold, placement, twin, pipeline tests
- klbf: ffx (+ rgb9e5, simple), hle ffx
- DoubleGhosty/cool_fox: fetchmem, host/rtstamps, port_rt, rootsig, hle xaudio2, dualsense, dsp/convolve
- miranda / asda: ahead, alias_rt, dxr, gpudetile, heap_marks, hlsl, host/{font, menu, shadertime, two_queues, upq}, indirect/merge, lost, mesh_rest, pipeline/samplers, sampled, save_share, hle bink, mnk, dsp/convolve
- mandy: host/{card_profile, card_time, lean, menu, timeline}, uma_driver, vrs, ...
- unified: agility, host/{font, menu}, ofg, ownership, save_share, hle fidelityfx_interpose, mnk
- Dathinel: backreads, cardmeter, drvwatch, fpsbox, framelog, heap_pass, heap_worker, plaincopy, profile, queue2, renderdoc, shot, spread, stats
- revictory: bake, bigalloc, commit, flash, framegen, host/{early, joints, preludes, prep, rec, send_stage, upq}, late, ledger, lightprobe, list/{groups, syncs}, overlay/*, ...
- xmem: clock, draw/tiled, gpuvm, host/{image_fence, rec, tiles, write_pages}, jobs, lightprobe, memory/card, pipeline/{prepared, variants}, port_heap, records, texlate, texture/{action_memory, ledger}, um, ...
- sley: host/rtstamps, port_rt, rootsig; vix: host/rec

- dazacode/vilauncher (2026-11-30, v2.0.0): Tauri launcher (fork of Mandyhub), builds/starts VIctory forks; presets Fast/Balanced/Best (Series S half/three-quarter scale, Series X full), memory saver from VIctory-LITE, VICTORY_NATIVE_SIZE for non-16:9 screens. No changes to the emulator core, nothing about black spots: nothing to port; its prebuilt exe is not run here.

- Whiplash (2026-11-30): team build, not on GitHub (zip via torrent / Fluxer server only); said to build on DexNom/VIctory (DexNom RayTime). Its installer exes are not run here. DexNom/VIctory fetched (remote `dexnom`): last public commit 2026-11-27; AMD-first, ray tracing, Series X 1440p->4K on an RX 7900 XTX; NVIDIA "experimental, untested". Nothing ported yet: its translator work overlaps upstream's, which this fork now uses.
- Whiplash-NVIDIA measured here (2026-11-30, built from the torrent's source, separate data/cache copy): median 4.4 fps at the parking lot where this fork does 9.3-9.5; 17.8 GB private RAM, VRAM over budget (4.0 of 3.3 GB), host waits 80-101 ms a frame. Candidates to port one at a time with A/B: gpu_owned.rs (GPU-resident pieces), on-demand mips, VRAM auto-budget.
- ITzNomadic/VIctory v0.4.0 (ce8f46eb, 2026-11-29): RDNA1 bring-up branch, one 3,258-line commit (async compute relay, PreludeBatch, CAS/AF); not ported: AMD-specific, async compute reset this card before.

- 2026-11-30 15:45: foxhound unchanged since 7281175 (launcher tiers: under 10 GB Series S + DLSS Performance). Re-measured on our build: Performance 6.5 vs Balanced 7.5-7.6 median on the same walk, card ~65% busy on average: not taken.

- 2026-11-30 23:55: AirKyzzZ/VIctory-NVIDIA (user link): main equals trustno1 VIctory-NVIDIA main (c71899d9e); own branch fix/procmem-named-count only corrects a process-memory log count (procmem.rs, 1 line): nothing to port.
