# Handoff (Stand 2026-11-29 19:00)

Worktree: C:\Users\User\Documents\Codex\2026-11-27\victory-rtx3050-fg, Branch `memlayer` (nur lokal committet).
Hardware: MEDION ERAZER Crawler E30, RTX 3050 Laptop 4 GB, i5-12450H (4 P-Kerne mit HT + 4 E-Kerne = 12 logische),
16 GB RAM. CPU im Spiel bei ~98 °C, im Schnitt ~3,2 GHz. Drei Monitore; das Spiel liegt auf "KG241Q S".

## Bestwert-Konfiguration (aktiv in `start-fg2.ps1`)
- DLSS **Balanced**, **keine Frame Generation** (FSR FG ruckelt bei ~7 echten fps; Variante mit FG:
  `start-fg2-withfg.ps1`), Streamline-Present, Series S (Standard in play-nvidia).
- **2 Bilder Vorlauf** (`VICTORY_SUBMIT_FRAMES=2`): lange Bilder (p90) 195 -> 157 ms, zweimal bestätigt; 3 bringt nichts.
- **Wachhalter aus** (`VICTORY_CARD_AWAKE=0`): Takt bleibt ohne ihn gleich, 7,8 statt 7,2 fps im selben Lauf.
- Pools gegen Wartezeiten auf den Listen-Threads (alle an, im Code): `VICTORY_SCRATCH_KEEP` (256 MB Scratch-Chunks
  statt 48), `VICTORY_UPLOAD_POOL`, `VICTORY_BATCH_POOL`, `VICTORY_LIST_BUDGET_POOL`, `VICTORY_RELEASE_BATCH`.
- Port 1 (Konstanten in place, `PORT_LIMIT_GB=1024`), Port 2 (Deskriptor-Stores), `PORT_PLAIN=0`.
- **Thread-Prioritäten** (die Gewinne des Abends, der Frame hängt an den Spiel-Threads):
  - `VICTORY_HELPER_PRIORITY=0`: unsere Helfer normal statt above normal (A/B 119 vs 124 ms).
  - `VICTORY_TITLE_BOOST=2`: Spiel-Threads mit 0/1 eine Stufe höher, unter normal -> normal.
  - `VICTORY_DSTORAGE_PRIORITY=1`: Streaming-Worker above normal (Spiel wartet auf sie; 2 = schlechter).
- Ergebnis: **~8,7 echte fps nachts, ~7,5 tagsüber** (Spielzeit läuft weiter!), ~15-17 angezeigt.
- Nutzer-Rückmeldung 11:05: "flüssig, kein Stutter".

## Messprotokoll (neu: 29.11. abends)
`powershell -File bench\stop-game.ps1` (beendet Spiel + nur unsere Startfenster, wartet bis fg2.log frei), dann
`Start-Process powershell -WindowStyle Hidden -RedirectStandardOutput .. -File bench\start-ab.ps1 -Ab '40,SCHALTER' [-Frames 1] [-Extra 'K=V;K=V']`
(minimiert startete oft verzögert/gar nicht). play-nvidia löscht unbekannte VICTORY_-Variablen: nur über -Ab/-Extra setzen!
Auswertung: Zeilen "A/B phase N bits B ... median, p90" im Log.

## Messprotokoll (alt)
`Start-Process powershell -WindowStyle Minimized ... start-fg2.ps1` -> `$TEMP\front.ps1` (Hidden) -> Enter 0,4 s
(Kontoauswahl = A) -> 80 s warten -> Kamera 2x (L 30 s, J 30 s) -> `bash bench/med.sh 20`.
- Streuung zwischen Läufen ±0,5 fps, **Tag/Nacht ±1,2 fps**: jede Änderung zweimal messen und gegen eine
  Grundmessung zur selben Tageszeit vergleichen; wo möglich `VICTORY_AB=30,SCHALTER` (A/B im selben Lauf).
- Screenshot nach dem Batch einzeln aufnehmen (im Batch kommt oft grau); ggf. `request_access victory.exe` erneut.
Tastatur = Pad: Enter A, Backspace B, WASD, IJKL.

## Messwerkzeuge (alle aus, nur bei Bedarf)
| Schalter | Was |
|---|---|
| `VICTORY_THIN_OPS=1` | CPU-Zeit der Listen-Übersetzung je Aufrufart |
| `VICTORY_COSTS=1` | Schritte von bind/tables/ExecuteIndirect |
| `VICTORY_STAGES=1` | Release-Spans je Thread (inklusive Unter-Spans) |
| `VICTORY_SAMPLE=1` | Sampler der unbenannten Threads (Spiel/Treiber), zyklengewichtet |
| `VICTORY_TIMELINE="s+s,frames,PFAD"` | nur Diagnose-Build (`cargo build --profile diag --features diagnostics`); Pfad mit `/`! |
| `VICTORY_BCPACK_DUMP=ordner` | echte BCPack-Anfragen mitschneiden; Benchmark `dump_bench` in victory-formats |
| `VICTORY_AB=sek,SCHALTER` | A/B im selben Lauf für `toggled!`-Schalter |

## Messwerkzeuge (neu 29.11.)
| Werkzeug | Was |
|---|---|
| Logzeile "new memory waited for ... by caller and thread" | MakeResident-Wartezeit je Code-Stelle/Thread (alle 10 s) |
| Logzeile "draws waited for pipelines" | Bilder, die auf Shader-Übersetzung warten (warmer Cache: keine) |
| `VICTORY_SAMPLE=1` (korrigiert) | Stichproben in Warte-Systemaufrufen werden nicht mehr der Wartefunktion angerechnet |
| `bench\symbolize.ps1 0x...` | victory.exe-Offsets -> Funktionsnamen (dbghelp + PDB) |
| `VICTORY_CARD_AWAKE=turns` | Wachhalter 20 s an/aus im selben Lauf |
| `nvidia-smi --query-gpu=utilization.gpu,clocks.gr,power.draw -l 1` | GPU-Last (mit Wachhalter an immer 100 %!) |

## Was die Messungen zeigen (29.11. abends)
- Spiel-Threads warten 0 ms auf uns; ~75 % ihrer Stichproben warten aufeinander. Unser Code auf ihnen: fast nur Opus-Audio.
- GPU ohne Wachhalter ~95 % beschäftigt bei ~42 W (Limit 55 W), Takt 1940 MHz: nahe GPU-Limit, aber **nicht**
  auflösungsabhängig (DLSS Performance = Balanced; Schatten 1280 px + Volumetrie 128 px: kein Gewinn).
- Laptop: Control Center schon "Gaming Modus", Lüfter 100 %, CPU 98 °C -> Kühlung von außen hilft (Nutzer: Ventilator).
- Verworfen heute: Barrieren-Filter (nur 10-15 % der Gruppen, kein Gewinn), Pipeline-Wartebudget (wartet nie),
  3 Bilder Vorlauf, DLSS Performance, Low Shadows/Volumetric.

## Was die Messungen zeigen (älter)
1. **Der Frame hängt am Code des Spiels selbst** (Spiel-Threads warten auf Spiel-Threads; mit `SUBMIT_FRAMES=2`
   wartet das Spiel 0 ms auf uns, gleiche fps). Die CPU ist voll (~8 von 12 Kernen, ~97 %).
2. Deshalb wirken **Prioritäten** (wer bei voller CPU zuerst rechnet), CPU-Einsparungen in unseren
   Hintergrund-Threads dagegen kaum (`FSR_NO_SPIN` spart 0,8 Kerne, `VIEWS_KEEP`, `CONST_ONCE`, `APU_SILENT`: 0).
3. Spiel setzt selbst 26x HIGHEST, 11x TIME_CRITICAL, 14x normal; pinnt 8 Threads auf P-, 14 auf E-Kerne.
4. Unser Anteil auf Spiel-Threads ist fast nur Opus-Audio (nicht auf dem Frame-Pfad).
5. DLSS-Modus ändert die fps kaum (CPU-Engpass); Balanced ist der beste Kompromiss.

## Verworfen (gemessen, kein Gewinn)
PORT_PLAIN, PORT_PLAIN_MAX_MB, DLSS Ultra Performance/Quality, WC_NO_BACK, SLOW_LISTS, 6 THIN-Threads,
PORT_CBV in place, CONST_ONCE, VIEWS_KEEP, DSTORAGE_LOW, DSTORAGE_PRIORITY=2, FSR_NO_SPIN, SUBMIT_FRAMES=2,
TITLE_AFFINITY=0/fast, FAST_CORES=0, LIST_BELOW, SUBMIT_PRIORITY=2, RELAY_PRIORITY=1, TITLE_CAP,
BURY_ASIDE, Kartenpuffer 256 MB, schnellere BCPack-Spurschleife (1,02x).

## Offen
- tn1-Release v2026.11.29.01 aus Quellcode gebaut (`..\tn1-release`, Start `bench\start-tn1rel.ps1`, eigener Cache):
  erster Start nur 0,1-0,8 fps (Shader-Neuübersetzung) und 0x8007000E; zweiter Start mit warmem Cache steht aus
  (der Start durch Claude wird von der Rechteprüfung blockiert, der Nutzer startet selbst).
- Spielstand-Sicherung: `%LOCALAPPDATA%\VIctory-backup-20261129-1113`.
- Dunkle Gesichter im Gegenlicht/nachts (Licht-Schalter nur mit Zustimmung des Nutzers ändern).
- Beobachtet: kurzer Lade-Hänger (~30 s "reagiert nicht"), dunkler runder Fleck am Dach (Nachtszene), Ursache offen.
