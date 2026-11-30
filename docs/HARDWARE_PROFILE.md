# Hardware profile (measured 2026-11-30)

| Part | Value |
|---|---|
| CPU | Intel i5-12450H (4 P-cores with HT + 4 E-cores, 12 threads), AVX2 |
| CPU clock in game | 175-190 % of 1.83 GHz = ~3.2-3.5 GHz under load (max ~4.4); earlier 98 °C, fans at max |
| GPU | NVIDIA RTX 3050 Laptop, 4 GB, 32-lane waves only (no WaveSize 64), D3D12 budget 3.37 GB |
| RAM | 15.7 GB usable |
| Pagefile | C:\pagefile.sys, fixed 24 GB, on NVMe SSD (FORESEE XP2000F 512 GB); peak use seen 5.3 GB |
| Game profile | Series S, DLSS Balanced (render 1113x626 -> 1920x1080) |

## What limits the frame (walking through new areas)

- **RAM**: the game process holds ~14-16.5 GB private on 15.7 GB; only 2-5 GB of it stays in RAM,
  5,000-53,000 pages a second come back from the SSD. Copies that touch paged-out memory stall
  (up to 128 ms a frame). This is the main cause of stutter while walking (bench/nightlog.md 14:35).
- Our part of it (log): host copies of title buffers 3.2 GB (2.8 GB "loose windows", title memory
  held twice), host textures 1.8 GB, graphics resources in system RAM ("shared") 5.6 GB,
  texture pool 1.1 GB.
- Other programs without the game: Claude app ~2.4 GB private, ChatGPT ~1.0 GB, FanSpeedSetting
  ~0.5 GB, Edge WebView ~0.4 GB.
- Standing still (little streaming): the title's own code, ~105 ms a frame.

## Measured references

- Walking (exit car with Z): median 5.5-6.8 fps, frame p50 181 ms, p90 223 ms, max 339 ms.
- Standing / in the car at the parking lot: median 9.3-9.5 fps.
