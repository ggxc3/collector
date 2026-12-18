# Collector

Desktopová plocha pre Windows x64 a Mac s Apple Silicon. V Ruste 1.100.1 s GPUI 0.3 a GPUI Kit 1.0.

## Stiahnuť najnovšiu verziu

[**Inštalátor pre Windows x64**](https://github.com/ggxc3/collector/releases/latest/download/Collector-Setup.exe) · [Windows bez inštalácie](https://github.com/ggxc3/collector/releases/latest/download/Collector-Windows-x64.zip) · [Mac s Apple Silicon](https://github.com/ggxc3/collector/releases/latest/download/Collector-macOS-arm64.zip) · [Všetky vydania](https://github.com/ggxc3/collector/releases)

Vyber si jeden balík podľa zariadenia. Každý obsahuje 100mscript s filtrami a XML → CSV. Na stiahnutie ani na aktualizácie od verzie 0.1.2 nepotrebuješ účet GitHub.

**Ak verzia 0.1.0 alebo 0.1.1 pýta prihlásenie ku GitHubu**, zatvor Collector aj oba nástroje. Vo Windows znova spusti najnovší inštalátor bez odinštalovania pôvodnej verzie. Pri prenosnej verzii rozbaľ celý nový ZIP do nového priečinka a spúšťaj Collector z neho. Na Macu nahraď `Collector.app` v Aplikáciách. Tento ručný krok stačí urobiť raz.

**Windows s inštalátorom.** Spusti `Collector-Setup.exe`. Po dokončení stačí ponuka **Štart → Collector**. Inštalátor môžeš zo Stiahnutých súborov odstrániť. Všetky súbory programu sú v priečinku používateľa. Otvoríš ho cez Win + R zadaním `%LOCALAPPDATA%\sk.ggxc3.collector`.

```text
sk.ggxc3.collector\
  Collector.exe     spúšťač, na ktorý vedie odkaz v ponuke Štart
  Tools\            pôvodné verzie pribalených nástrojov
  installed\        novšie verzie stiahnuté po kliknutí na aktualizáciu
```

Pri ďalšom spustení ten istý odkaz otvorí aktualizovanú verziu. Staršiu verziu si Collector ponecháva kvôli návratu späť. Program odinštaluješ cez Nastavenia → Aplikácie. Stiahnuté verzie v `installed` ostanú zachované aj pre prenosnú kópiu na rovnakom účte.

**Windows bez inštalácie.** Rozbaľ ZIP napríklad do `C:\Collector`. Spúšťaj `C:\Collector\Collector.exe`. Ponechaj pri ňom priečinok `Tools`. Samotný ZIP môžeš vymazať. Aktualizácie sa ukladajú do rovnakého používateľského priečinka `installed` ako pri inštalátore. Rozbalený priečinok je potrebný aj po aktualizácii.

**Mac.** Rozbaľ ZIP a presuň `Collector.app` do priečinka Aplikácie. Aktualizácie sa uložia do `~/Library/Application Support/sk.ggxc3.collector/installed`.

## Používanie

- **Kliknutie na ikonu** otvorí lokálnu aplikáciu aj bez internetu. Zelená šípka pri ikone aktualizuje iba danú aplikáciu. Oblak stiahne chýbajúcu aplikáciu.
- **Aktualizácie** zobrazia verzie, veľkosť a prípadnú chybu. Kontrola prebehne pri štarte, každé tri hodiny alebo cez F5. Samotné balíky sa sťahujú až po kliknutí.
- **Aktualizovať Collector** je vľavo dole. Keď je dostupná nová verzia, kliknutie stiahne overený balík. Tlačidlom **Reštartovať Collector** ho otvoríš.
- Vedľa názvu nástroja vidíš jeho verziu. Pod ním sa každú minútu obnovuje údaj ako „pred 12 minútami“, „pred 3 hodinami“ alebo „pred 2 dňami“. Prejdi myšou nad ikonu a uvidíš presný miestny čas. Pri pribalenom nástroji ide o čas pribalenia, pri stiahnutom o čas inštalácie aktívnej verzie. Samotná kontrola verzií tento údaj nemení.
- **Esc** sa vráti na plochu. Klávesom Tab vyberieš ovládací prvok a Enter ho aktivuje.

## Pridanie aplikácie

Zoznam aplikácií určuje autor vydania. Collector ho pri kompilácii vloží do programu. Používateľ nemôže pridať vlastný nástroj ani zmeniť zoznam lokálnym súborom.

1. Pridaj do [apps.toml](apps.toml) nový blok podľa príkladu nižšie a over ho cez `cargo test --locked`.
2. Commitni zmenu do `main` a spusti v GitHub Actions **Release (semver)**.
3. Po aktualizácii a reštarte Collectora sa nová ikona objaví na ploche. Používateľ si nástroj stiahne kliknutím na oblak. Ďalšie verzie nástroja už vydávaš samostatne.

```toml
[[app]]
id = "merac"
name = "Merač"
repo = "vlastnik/merac"
description = "Spracovanie meraní"
```

Takýto nástroj môže byť samostatná aplikácia v Ruste. Nevyžaduje špeciálne knižnice ani spoločnú verziu GPUI. Stabilné vydanie s tagom `v1.2.3` štandardne obsahuje `merac_1.2.3.exe` a/alebo `merac_1.2.3_macos_arm64.zip` s cestou `merac.app/Contents/MacOS/merac`. Pre vlastné názvy alebo filtre v ZIP doplň príslušné riadky pod daný záznam.

```toml
windows = { asset = "Merac_{version}_windows_x64.zip", bin = "Merac.exe" }
macos = { asset = "Merac_{version}_macos_arm64.zip", bin = "Merac.app/Contents/MacOS/merac" }
```

ID používaj trvalé a malými písmenami bez medzier. Zmena v repozitári sa do nasadených verzií prenesie až vydaním nového Collectora.

## Aktualizácie a súkromie

Collector, 100mscript a XML → CSV používajú vlastné verejné GitHub Releases. Kontrola verzií aj sťahovanie začínajú bez prihlásenia. Ak pôvodný repozitár Collectora vráti HTTP 404 a máš výslovne nastavenú premennú `COLLECTOR_GITHUB_TOKEN`, Collector zopakuje požiadavku s týmto tokenom. Táto možnosť je určená len na prístup k súkromnej kópii v `ggxc3/collector` s oprávnením **Contents / Read**. Iným repozitárom sa token neposiela. Prístupové údaje do aplikácie nevkladaj.

Workflow **Release (semver)** publikuje vydanie v repozitári, v ktorom ho spustíš. Jeho viditeľnosť platí pre kód aj vydania. Ak chceš distribuovať podpísané balíky cez samostatný verejný repozitár, nastav pred zostavením `COLLECTOR_RELEASE_REPO` na `vlastnik/baliky` v Settings → Secrets and variables → Actions → Variables. Tým zmeníš zdroj aktualizácií v danej zostave. Do samostatného repozitára treba ešte publikovať schválené balíky a podpisy s rovnakým tagom. Overovanie podpisu Collectora ostane zapnuté.

Každý nový balík musí obsahovať SHA-256 v [metadátach GitHubu](https://docs.github.com/en/rest/releases/assets). Všetky tri vlastné aplikácie vyžadujú aj podpis Ed25519. Výnimkou sú presne určené odtlačky troch balíkov vydaných pred zavedením podpisov. Pri pridanej aplikácii bez `key` je zdrojom dôvery GitHub a kontroluje sa iba SHA-256. Pre novú aplikáciu odporúčam zapnúť aj podpisovanie.

1. Jednorazovo spusti `python3 scripts/setup-signing.py vlastnik/merac` s OpenSSL 3+ a GitHub CLI. Skript uloží súkromný kľúč iba do Actions secret `COLLECTOR_SIGNING_KEY` daného repozitára. Existujúci kľúč neprepíše.
2. Verejný kľúč z výstupu zapíš do `key` daného záznamu. Kľúče pre vstavané aplikácie už sú nastavené.
3. Vydanie podpíš na Linuxe podľa [workflow](.github/workflows/release.yml) skriptom [sign.sh](scripts/sign.sh). Ku každému balíku prilož `.sig` s podpisom výstupu `shasum -a 256` pre samotný názov balíka.

Každá verzia sa rozbalí do vlastného priečinka. Až po kontrole balíka a spustiteľného súboru Collector atomicky zmení aktívnu verziu. Rozbehnutá aplikácia môže dokončiť prácu. Tlačidlom so zakrivenou šípkou sa dá vrátiť predchádzajúca verzia. Pôvodný Collector pri štarte počká na potvrdenie, že nová verzia otvorila okno. Pri chybe obnoví predchádzajúci výber a ponúkne pôvodnú aplikáciu. Prepínač `--original` preskočí spustenie aktualizovanej verzie.

## Vývoj a vydanie

```sh
rustup update stable
cargo run --locked
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked -- --ignored
```

Vyžaduje sa Xcode s Metal na Macu alebo Visual Studio Build Tools a Windows SDK vo Windows. Na Macu vytvorí `cargo run --features preview -- --preview` náhľady s ukážkovými verziami v `target/`. Priečinok pre stav a balíky možno pre testy presmerovať cez `COLLECTOR_HOME`. Inak je v `sk.ggxc3.collector` v Application Support alebo LocalAppData.

Vo Windows zostav `cargo build --release --locked`. Na Macu spusti `bash scripts/package-macos.sh` pre `target/release/Collector.app` a ZIP v `target/dist`. Voliteľne odovzdaj skriptu ako argumenty už zostavené balíky `100mscript.app` a `XmlToCsv.app` na prvé spustenie bez internetu. Pre vývoj možno cestu k priečinku Tools nastaviť v `COLLECTOR_TOOLS`.

### Vydať novú verziu

1. Na GitHube otvor [Actions → Release (semver)](https://github.com/ggxc3/collector/actions/workflows/release.yml), klikni na **Run workflow** a vyber vetvu `main`.
2. Zvoľ `patch`, `minor`, `major` alebo zadaj vyššie číslo `X.Y.Z`. Počas zostavenia ponechaj vetvu `main` na tom istom commite. Pri súbežnej zmene sa vydanie zastaví pred odoslaním značky.
3. Workflow otestuje obe platformy, inštaláciu a odinštalovanie vo Windows, overí podpisy a obsah balíkov, zapíše číslo verzie do `main` a vytvorí značku `vX.Y.Z`. V [Releases](https://github.com/ggxc3/collector/releases/latest) sa objaví nové vydanie s označením Latest. Odkazy na stiahnutie v úvode sa nemenia.

Obe platformy dostanú rovnaké stabilné verzie nástrojov vybrané pri štarte vydania. Pre pôvodné 100mscript 0.4.0 a XML → CSV 0.2.0 používa [výber verzií](scripts/resolve-tools.py) otestované commity s novým GPUI a podporou Macu. Pri novších vydaniach sa použije commit príslušnej značky. Neskoršiu samostatnú aktualizáciu nástroja ponúkne Collector aj bez nového vydania plochy.

Plné balíky majú stále názvy. Menšie súbory `Collector_X.Y.Z.exe` a `Collector_X.Y.Z_macos_arm64.zip` slúžia na aktualizáciu samotnej plochy. Balíky majú podpisy Ed25519 v samostatných súboroch `.sig`. Balík pre Mac má lokálny podpis bez notarizácie a EXE nemá podpis Authenticode.

Na samostatné skúšobné zostavenie s pevne vybranými commitmi slúži [Offline bundle](.github/workflows/offline.yml). Výsledok nájdeš v Artifacts daného behu. Číslo verzie a zoznam vydaní zostanú nezmenené.
