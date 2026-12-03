#!/usr/bin/env python3
"""Offline, dependency-free analysis of the existing VICTORY_FRAME_TRACE stream.
No process launching, game modification, upload or raw log retention.
"""
from __future__ import annotations
import argparse
import datetime as dt
import hashlib
import json
import math
import re
import statistics
import sys
from pathlib import Path

ANSI = re.compile(r"\x1b\[[0-?]*[ -/]*[@-~]")
TRACE = re.compile(r"\binterval_us\s*=\s*(\d+)\b")
HEX40 = re.compile(r"^[0-9a-f]{40}$")
HEX64 = re.compile(r"^[0-9a-f]{64}$")
MATCH_FIELDS = ("scenario", "route", "save_id", "gpu", "vram_gb", "cpu", "ram_gb",
                "driver", "resolution", "internal_resolution", "upscaler",
                "settings_id", "frame_generation", "cache_state", "launch_method",
                "target_seconds")
THRESHOLDS = (10, 15, 20, 30)
MAX_LOG_BYTES = 256 * 1024 * 1024

def decode(raw):
    if raw.startswith((b"\xff\xfe",b"\xfe\xff")):
        return raw.decode("utf-16")
    if b"\x00" in raw[:256]:
        return raw.decode("utf-16-le")
    return raw.decode("utf-8-sig")

def sha256_file(path):
    h = hashlib.sha256()
    with Path(path).open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()

def validate(m):
    if not isinstance(m,dict):
        raise ValueError("metadata must be an object")
    required=set(MATCH_FIELDS)|{"build_commit","binary_sha256","outcome","visual_check","start_line","end_line","captured_utc","hardware_metrics"}
    missing=required-m.keys()
    if missing:
        raise ValueError("missing metadata fields: "+", ".join(sorted(missing)))
    if not isinstance(m["build_commit"],str) or not HEX40.fullmatch(m["build_commit"]):
        raise ValueError("full lowercase commit SHA required")
    if not isinstance(m["binary_sha256"],str) or not HEX64.fullmatch(m["binary_sha256"]):
        raise ValueError("full lowercase binary SHA256 required")
    if type(m["frame_generation"]) is not bool:
        raise ValueError("frame_generation must be true or false (verified from runtime log)")
    if m["outcome"] not in ("completed","crashed","aborted","unknown") or m["visual_check"] not in ("pass","fail","unknown"):
        raise ValueError("invalid outcome or visual_check")
    if m["cache_state"] not in ("warm","cold","unknown"):
        raise ValueError("invalid cache state")
    for k in ("vram_gb","ram_gb","target_seconds"):
        if type(m[k]) not in (int,float) or not math.isfinite(m[k]) or m[k]<=0:
            raise ValueError("invalid "+k)
    for k in set(MATCH_FIELDS)-{"vram_gb","ram_gb","target_seconds","frame_generation","cache_state"}:
        if not isinstance(m[k],str) or not m[k].strip() or len(m[k])>160 or "\n" in m[k]:
            raise ValueError("invalid "+k)
    for k in ("start_line","end_line"):
        if type(m[k]) is not int or m[k]<1:
            raise ValueError("invalid "+k)
    if m["end_line"]<m["start_line"]:
        raise ValueError("invalid selected range")
    ts=dt.datetime.fromisoformat(m["captured_utc"].replace("Z","+00:00"))
    if ts.utcoffset()!=dt.timedelta(0):
        raise ValueError("captured_utc must be UTC")
    hw=m["hardware_metrics"]
    if not isinstance(hw,dict):
        raise ValueError("hardware_metrics must be object; unknown metrics null")
    allowed={"peak_private_ram_mib","peak_working_set_mib","peak_vram_mib","mean_cpu_pct","mean_gpu_pct","peak_commit_mib","peak_shared_gpu_mib"}
    if set(hw)-allowed:
        raise ValueError("unrecognized hardware metrics")
    for k,v in hw.items():
        if v is not None and (type(v) not in (int,float) or not math.isfinite(v) or v<0 or (k.endswith("_pct") and v>100)):
            raise ValueError("invalid hardware metric "+k)
    # Copy only whitelisted fields. Never include machine names, log paths or free-form notes.
    return {k:m[k] for k in sorted(required)}

def parse_frames(text,start,end):
    lines=text.splitlines()
    if end>len(lines):
        raise ValueError("selected range exceeds log length")
    frames=[]
    malformed=0
    for line in lines[start-1:end]:
        line=ANSI.sub("",line)
        if "title origin interval" not in line:
            continue
        match=TRACE.search(line)
        if not match or int(match[1])<=0:
            malformed+=1
            continue
        frames.append(int(match[1]))
    if malformed:
        raise ValueError("malformed/zero frame interval: "+str(malformed))
    if not frames:
        raise ValueError("no raw title-origin frame trace found; do not reconstruct lows from host FPS summaries")
    return frames

def low_rate(slowest,p):
    n=max(1,math.ceil(len(slowest)*p))
    return 1_000_000*n/sum(slowest[:n])

def summarize(frames):
    if not frames or any(type(x) is not int or x<=0 for x in frames):
        raise ValueError("positive integer microsecond intervals required")
    total=sum(frames)
    seconds=total/1e6
    slow=sorted(frames,reverse=True)
    # Time-weighted fraction, not percent of sample rows. All stalls count.
    share={str(t):100*sum(x for x in frames if x*t<=1_000_000)/total for t in THRESHOLDS}
    # Non-overlapping full 10s windows; assign frame completions at their endpoint.
    # A long stalled frame therefore creates zero-FPS windows. Exclude only the
    # final incomplete window and report that fact.
    count=total//10_000_000
    windows=[0]*count
    elapsed=0
    for x in frames:
        elapsed+=x
        idx=(elapsed-1)//10_000_000
        if idx<count:
            windows[idx]+=1
    window_fps=[x/10 for x in windows]
    return {"frames":len(frames),"duration_seconds":seconds,
            "average_fps":len(frames)/seconds,
            "median_frame_rate_fps":1e6/statistics.median(frames),
            "one_percent_low_fps":low_rate(slow,.01),
            "point_one_percent_low_fps":low_rate(slow,.001),
            "one_percent_low_samples":math.ceil(len(frames)*.01),
            "point_one_percent_low_samples":math.ceil(len(frames)*.001),
            "median_frame_ms":statistics.median(frames)/1000,
            "p95_frame_ms":sorted(frames)[math.ceil(.95*len(frames))-1]/1000,
            "p99_frame_ms":sorted(frames)[math.ceil(.99*len(frames))-1]/1000,
            "worst_frame_ms":max(frames)/1000,
            "frames_over_100ms":sum(x>100_000 for x in frames),
            "frames_over_250ms":sum(x>250_000 for x in frames),
            "frames_over_2s":sum(x>2_000_000 for x in frames),
            "time_at_or_above_fps_pct":share,
            "full_10s_windows":count,
            "unmeasured_tail_seconds":(total%10_000_000)/1e6,
            "worst_10s_fps":min(window_fps) if windows else None,
            "windows_at_or_above_fps_pct":{str(t):100*sum(x>=t for x in window_fps)/count if count else None for t in THRESHOLDS}}

def record(log,meta,binary):
    m=validate(meta)
    if sha256_file(binary)!=m["binary_sha256"]:
        raise ValueError("binary hash mismatch")
    if Path(log).stat().st_size>MAX_LOG_BYTES:
        raise ValueError("log exceeds 256 MiB; provide an explicitly delimited copy")
    raw=Path(log).read_bytes()
    frames=parse_frames(decode(raw),m["start_line"],m["end_line"])
    metrics=summarize(frames)
    # A sustained threshold is a conservative test criterion, not a guarantee.
    complete=(m["outcome"]=="completed" and m["visual_check"]=="pass" and
              m["frame_generation"] is False and m["cache_state"]=="warm" and
              m["target_seconds"]>=300 and metrics["duration_seconds"]>=m["target_seconds"] and
              metrics["full_10s_windows"]>=30 and all(str(m[k]).lower()!="unknown" for k in MATCH_FIELDS))
    sustained={str(t): bool(complete and metrics["one_percent_low_fps"]>=t and
              metrics["worst_10s_fps"]>=t and metrics["time_at_or_above_fps_pct"][str(t)]>=95)
              for t in THRESHOLDS}
    identity={"metadata":m,"trace_sha256":hashlib.sha256(raw).hexdigest()}
    return {"schema":1,"id":hashlib.sha256(json.dumps(identity,sort_keys=True).encode()).hexdigest(),
            **identity,"metrics":metrics,"eligible_sustained_test":complete,"sustained_threshold_pass":sustained}

def compare(old,new):
    a,b=old["metadata"],new["metadata"]
    mismatches=[k for k in MATCH_FIELDS if a[k]!=b[k]]
    if any(not x["eligible_sustained_test"] for x in (old,new)):
        mismatches.append("incomplete_or_unverified_test")
    if any(abs(x["metrics"]["duration_seconds"]-x["metadata"]["target_seconds"])>max(5,x["metadata"]["target_seconds"]*.05) for x in (old,new)):
        mismatches.append("test_duration_outside_tolerance")
    if mismatches:
        return {"comparable":False,"reasons":mismatches}
    am,bm=old["metrics"],new["metrics"]
    keys=("average_fps","one_percent_low_fps","point_one_percent_low_fps","p99_frame_ms","worst_10s_fps")
    delta={k:100*(bm[k]-am[k])/am[k] if am[k] else None for k in keys}
    return {"comparable":True,"delta_percent":delta,
            "review_required":any(delta[k] is not None and delta[k]<=-5 for k in ("average_fps","one_percent_low_fps","worst_10s_fps")) or (delta["p99_frame_ms"] is not None and delta["p99_frame_ms"]>=5),
            "note":"5% review threshold, not statistical significance; repeat matched A/B tests."}

def report(r,baseline=None):
    m=r["metadata"];v=r["metrics"]
    f=lambda n:f"{n:.2f}" if n is not None else "unknown"
    lines=["# Performance status — measured run","",
           "Evidence: title-origin intervals, not generated/displayed frames.",
           f"Build: {m['build_commit']} | SHA256: {m['binary_sha256']}",
           f"Captured: {m['captured_utc']} | Outcome: {m['outcome']} | Visual check: {m['visual_check']}",
           f"Scenario: {m['scenario']} | Route: {m['route']} | FG: {m['frame_generation']} | Cache: {m['cache_state']}",
           f"Duration: {f(v['duration_seconds'])} s | Frames: {v['frames']} | 10s windows: {v['full_10s_windows']}",
           "", "| Metric | Value |","|---|---:|"]
    for name,key in (("Average FPS","average_fps"),("Median frame-rate equivalent","median_frame_rate_fps"),("1% low FPS","one_percent_low_fps"),("0.1% low FPS","point_one_percent_low_fps"),("Worst 10s FPS","worst_10s_fps"),("P99 frame time ms","p99_frame_ms"),("Worst frame ms","worst_frame_ms"),("Frames over 250ms","frames_over_250ms"),("Frames over 2s","frames_over_2s")):
        lines.append(f"| {name} | {f(v[key])} |")
    lines+=["","| Threshold | Time at/above | Full 10s windows at/above | Sustained criterion |","|---|---:|---:|---|"]
    for t in THRESHOLDS:
        s=str(t)
        lines.append(f"| {t} FPS | {f(v['time_at_or_above_fps_pct'][s])}% | {f(v['windows_at_or_above_fps_pct'][s])}% | {'PASS' if r['sustained_threshold_pass'][s] else 'NOT ESTABLISHED'} |")
    lines+=["",f"Eligible sustained test: {r['eligible_sustained_test']}. No automatic claim of stable performance from an incomplete run.",
            f"Low sample counts: 1%={v['one_percent_low_samples']}, 0.1%={v['point_one_percent_low_samples']}; short samples are noisy.",
            "Hardware metrics (null = not measured): "+json.dumps(m["hardware_metrics"],sort_keys=True)]
    if baseline:
        lines+=["","Baseline comparison: "+json.dumps(compare(baseline,r),sort_keys=True)]
    return "\n".join(lines)+"\n"

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--log",required=True,type=Path)
    p.add_argument("--metadata",required=True,type=Path)
    p.add_argument("--binary",required=True,type=Path)
    p.add_argument("--baseline",type=Path)
    p.add_argument("--output",type=Path,default=Path(__file__).parent/"performance-local")
    args=p.parse_args()
    r=record(args.log,json.loads(args.metadata.read_text(encoding="utf-8-sig")),args.binary)
    baseline=json.loads(args.baseline.read_text(encoding="utf-8")) if args.baseline else None
    rendered=report(r,baseline)
    args.output.mkdir(parents=True,exist_ok=True)
    history=args.output/"history"
    history.mkdir(exist_ok=True)
    path=history/(r["id"]+".json")
    if not path.exists():
        with path.open("x",encoding="utf-8") as f:
            json.dump(r,f,indent=2,allow_nan=False)
    tmp=args.output/"PERFORMANCE_STATUS.tmp"
    tmp.write_text(rendered,encoding="utf-8")
    tmp.replace(args.output/"PERFORMANCE_STATUS.md")
    print(rendered)
    print("Local result: "+str(path))

if __name__=="__main__":
    try:
        main()
    except (ValueError,OSError,TypeError,KeyError) as e:
        print("Benchmark rejected: "+str(e),file=sys.stderr)
        sys.exit(2)
