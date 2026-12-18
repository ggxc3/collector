## Stiahnuť Collector v@VERSION@

Súčasťou balíkov sú **100mscript v@MEASURE@** a **XML → CSV v@XML@**. Po stiahnutí sa dajú používať aj bez internetu.

| Zariadenie | Stiahnutie | Prvé spustenie |
|---|---|---|
| **Windows x64** | **[Collector-Setup.exe](@BASE@/Collector-Setup.exe)** | Spusti inštalátor. Potom otvor Collector v ponuke Štart. |
| Windows x64 bez inštalácie | [Prenosný ZIP](@BASE@/Collector-Windows-x64.zip) | Rozbaľ celý ZIP. Spúšťaj `Collector.exe` a ponechaj priečinok `Tools` vedľa neho. |
| Mac s Apple Silicon | [Collector pre Mac](@BASE@/Collector-macOS-arm64.zip) | Rozbaľ ZIP a presuň `Collector.app` do priečinka Aplikácie. |

**Vo Windows stačí jedna z dvoch možností.** Inštalátor uloží program, pribalené nástroje aj neskoršie aktualizácie pod `%LOCALAPPDATA%\sk.ggxc3.collector`. Po inštalácii môžeš súbor `Collector-Setup.exe` odstrániť.

**Ak už máš Collector**, použi tlačidlo vľavo dole a po stiahnutí potvrď reštart. Zelená šípka pri ikone aktualizuje iba zvolenú aplikáciu. Na aktualizáciu súkromného Collectora potrebuješ prístup k repozitáru cez prihlásený GitHub CLI alebo vlastný token na čítanie.

Samostatné súbory `Collector_@VERSION@.exe` a `Collector_@VERSION@_macos_arm64.zip` slúžia na aktualizáciu. Súbory `.sig` obsahujú podpisy Ed25519. Windows balíky nemajú podpis Authenticode a Mac aplikácia nemá notarizáciu Apple.

[Vždy najnovšie vydanie](https://github.com/ggxc3/collector/releases/latest)
