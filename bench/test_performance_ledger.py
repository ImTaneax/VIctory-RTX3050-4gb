import hashlib
import tempfile
import unittest
from pathlib import Path
from performance_ledger import parse_frames,summarize,decode,record,compare,report

def meta(binary):
    return dict(scenario="open-world walking",route="route-a",save_id="seed-a",
                gpu="RTX 3050 Laptop",vram_gb=4,cpu="i5-12450H",ram_gb=16,
                driver="test",resolution="1920x1080",internal_resolution="1113x626",
                upscaler="DLSS Balanced",settings_id="profile-a",frame_generation=False,
                cache_state="warm",launch_method="direct",target_seconds=300,
                build_commit="a"*40,binary_sha256=hashlib.sha256(binary).hexdigest(),
                outcome="completed",visual_check="pass",start_line=1,end_line=9000,
                captured_utc="2026-12-03T00:00:00Z",hardware_metrics={})

class TestLedger(unittest.TestCase):
    def test_constant(self):
        r=summarize([100000]*3000)
        self.assertEqual(r["average_fps"],10)
        self.assertEqual(r["one_percent_low_fps"],10)
        self.assertEqual(r["worst_10s_fps"],10)
        self.assertEqual(r["time_at_or_above_fps_pct"]["10"],100)
    def test_stall_not_filtered(self):
        r=summarize([100000]*100+[21000000]+[100000]*100)
        self.assertEqual(r["frames_over_2s"],1)
        self.assertEqual(r["worst_10s_fps"],0)
        self.assertLess(r["one_percent_low_fps"],1)
        self.assertLess(r["time_at_or_above_fps_pct"]["10"],50)
    def test_trace_utf16_and_boundaries(self):
        s="menu\n\x1b[32m INFO victory_frame_trace: title origin interval token=4 interval_us=80000\x1b[0m\nhost: 99 fps\n"
        self.assertEqual(parse_frames(decode(s.encode("utf-16")),2,2),[80000])
        with self.assertRaises(ValueError):parse_frames(s,3,3)
        with self.assertRaises(ValueError):parse_frames("title origin interval interval_us=0",1,1)
    def test_full_run_and_regression(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d);b=p/"binary";b.write_bytes(b"fixture")
            m=meta(b"fixture"); log=p/"trace"
            log.write_text("title origin interval interval_us=33333\n"*9000)
            a=record(log,m,b)
            self.assertFalse(a["eligible_sustained_test"]) # just short of 300s
            log.write_text("title origin interval interval_us=33334\n"*9000)
            a=record(log,m,b)
            self.assertTrue(a["eligible_sustained_test"])
            self.assertFalse(a["sustained_threshold_pass"]["30"])
            self.assertTrue(a["sustained_threshold_pass"]["20"])
            log.write_text("title origin interval interval_us=40000\n"*7500)
            m["end_line"]=7500;m["build_commit"]="b"*40
            c=record(log,m,b)
            self.assertTrue(compare(a,c)["comparable"])
            self.assertTrue(compare(a,c)["review_required"])
            m["scenario"]="interior"
            self.assertFalse(compare(a,record(log,m,b))["comparable"])
            self.assertIn("NOT ESTABLISHED",report(a))
            m["binary_sha256"]="0"*64
            with self.assertRaises(ValueError):record(log,m,b)
    def test_no_claim_on_crash_or_framegen(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d);b=p/"binary";b.write_bytes(b"fixture")
            log=p/"trace";log.write_text("title origin interval interval_us=50000\n"*6000)
            m=meta(b"fixture");m["end_line"]=6000
            for key,val in (("outcome","crashed"),("frame_generation",True),("visual_check","unknown")):
                n=dict(m);n[key]=val
                self.assertFalse(record(log,n,b)["eligible_sustained_test"])

if __name__=="__main__":unittest.main()
