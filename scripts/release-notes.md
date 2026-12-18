## Stiahnuť Collector v@VERSION@

Súčasťou balíkov sú **100mscript v@MEASURE@** a **XML → CSV v@XML@**. Po stiahnutí sa dajú používať aj bez internetu. Účet GitHub nepotrebuješ.

| Zariadenie | Stiahnutie | Prvé spustenie |
|---|---|---|
| **Windows x64** | **[Collector-Setup.exe](@BASE@/Collector-Setup.exe)** | Spusti inštalátor. Potom otvor Collector v ponuke Štart. |
| Windows x64 bez inštalácie | [Prenosný ZIP](@BASE@/Collector-Windows-x64.zip) | Rozbaľ celý ZIP. Spúšťaj `Collector.exe` a ponechaj priečinok `Tools` vedľa neho. |

**Vo Windows stačí jedna z dvoch možností.** Inštalátor uloží program, pribalené nástroje aj neskoršie aktualizácie pod `%LOCALAPPDATA%\sk.ggxc3.collector`. Po inštalácii môžeš súbor `Collector-Setup.exe` odstrániť.

**Ak ti Collector 0.1.0 alebo 0.1.1 hlási, že vyžaduje prihlásenie**, zatvor Collector aj oba nástroje. Raz spusti nový inštalátor bez odinštalovania pôvodnej verzie. Pri prenosnej verzii rozbaľ celý nový ZIP do nového priečinka a spúšťaj Collector z neho.

**Od verzie 0.1.2** sa aktualizácie kontrolujú bez prihlásenia. Collector aktualizuješ tlačidlom vľavo dole a po stiahnutí potvrdíš reštart. Zelená šípka pri ikone aktualizuje iba vybranú aplikáciu.

Na kompaktnejšej ploche sú menšie ikony s verziou vedľa názvu. Pod nimi vidíš, koľko času uplynulo od pribalenia alebo aktualizácie aplikácie. Presný dátum a čas zobrazíš prejdením myšou nad ikonu.

Samostatný súbor `Collector_@VERSION@.exe` slúži na aktualizáciu plochy. Súbory `.sig` obsahujú podpisy Ed25519. Balíky pre Windows nemajú podpis Authenticode.

[Vždy najnovšie vydanie](https://github.com/ggxc3/collector/releases/latest)
