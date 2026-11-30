# Eigene Speicherschicht (nach Kelvaroqs Idee) – Plan

Ziel: die Kopierschleife (Seiten überwachen, kopieren, hochladen, zurückholen) für den Großteil des Spielspeichers abschaffen,
indem der Speicher direkt als Heap der Karte geöffnet wird (wie Port 1 für den 185-MB-Bereich).

Stand (02:17): Port 1 legt 1 Region in place (185 MB); 1 Region abgelehnt: "not one stretch of a section".

Schritte (Branch memlayer):
1. Messen: welche Titel-Puffer/Fenster die meisten Refresh-/Copy-back-Bytes erzeugen (Zähler pro Shadow ergänzen, Top-20 ins Log).
2. Die abgelehnte Region analysieren: warum nicht ein Stück einer Section (xmem.rs, port.rs); ob mehrere Views einzeln als Heaps geöffnet werden können.
3. Port 1 von "eine Region" auf "alle geeigneten Regionen" erweitern; jede Region einzeln messen (fps, Bild).
4. Danach: Texturen/Streaming-Speicher (anderer Allokator) prüfen.

## memlayer Schritt 1 (02:28)
Puffer-Refresh gesamt 120-210 ms/s (~15-25 ms pro Bild, über alle Threads). Verteilt auf viele 16-MiB-Bereiche: größter 0x95f000000 mit 9-12 ms/s (~1,5 ms/Bild), danach 0x960000000 4-7 ms/s, 0x11fb000000 ~4 ms/s. Kein einzelner heißer Bereich -> einzelne Bereiche in place bringen je nur ~1-2 ms/Bild.
