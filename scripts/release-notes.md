## Stiahnuť Collector v@VERSION@

Súčasťou balíkov sú **100mscript v@MEASURE@** a **XML → CSV v@XML@**. Po stiahnutí sa dajú používať aj bez internetu. Účet GitHub nepotrebuješ.

| Zariadenie | Stiahnutie | Prvé spustenie |
|---|---|---|
| **Windows x64** | **[Collector-Setup.exe](@BASE@/Collector-Setup.exe)** | Spusti inštalátor. Potom otvor Collector v ponuke Štart. |
| Windows x64 bez inštalácie | [Prenosný ZIP](@BASE@/Collector-Windows-x64.zip) | Rozbaľ celý ZIP. Spúšťaj `Collector.exe` a ponechaj priečinok `Tools` vedľa neho. |

**Vo Windows stačí jedna z dvoch možností.** Inštalátor uloží program, pribalené nástroje aj neskoršie aktualizácie pod `%LOCALAPPDATA%\sk.ggxc3.collector`. Po inštalácii môžeš súbor `Collector-Setup.exe` odstrániť.

## Aktualizácie iba na novšie vydania

Collector sa aktualizuje iba na vyššiu verziu. Vľavo dole zostáva tlačidlo na aktualizáciu alebo reštart a číslo verzie. Šípka na návrat k staršiemu Collectoru zmizla.

## Porovnanie verzií nástrojov

Pri **100mscript** a **XML → CSV** si môžeš naďalej vyskúšať predchádzajúcu verziu. Aktualizácia Collectora zachová tvoj výber pre každý nástroj.

Klikni na **číslo verzie** pri názve aplikácie na ploche alebo prejdi do **Aktualizácie → Verzie**. Ak staršiu verziu ešte nemáš, klikni na **Stiahnuť**. Potom funguje prepínanie aj bez internetu.

- **Otvoriť raz** spustí druhú verziu iba na skúšku.
- **Prepnúť** uloží výber aj po reštarte. Aktívnu verziu spoznáš podľa zelenej značky.
- **Vrátiť sa** obnoví novšiu verziu. Na ploche môžeš kliknúť aj na oranžovú šípku pri ikone.

Rozbehnutá aplikácia zostane otvorená. Mení sa iba verzia programu pri ďalšom spustení. Pri porovnávaní ulož výstupy do rôznych priečinkov, aby si ich neprepísal.

## Aktualizácia Collectora

**Ak ti Collector 0.1.0 alebo 0.1.1 hlási, že vyžaduje prihlásenie**, zatvor Collector aj oba nástroje. Raz spusti nový inštalátor bez odinštalovania pôvodnej verzie. Pri prenosnej verzii rozbaľ celý nový ZIP do nového priečinka a spúšťaj Collector z neho.

**Od verzie 0.1.2** sa aktualizácie kontrolujú bez prihlásenia. Collector aktualizuješ tlačidlom vľavo dole a po stiahnutí potvrdíš reštart. Zelená šípka pri ikone aktualizuje iba vybranú aplikáciu.

Samostatný súbor `Collector_@VERSION@.exe` slúži na aktualizáciu plochy. Súbory `.sig` obsahujú podpisy Ed25519. Balíky pre Windows nemajú podpis Authenticode.

[Vždy najnovšie vydanie](https://github.com/ggxc3/collector/releases/latest)
