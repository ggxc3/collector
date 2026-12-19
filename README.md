# Collector

Desktopová plocha pre Windows x64 v Ruste 1.100.1 s GPUI 0.3 a GPUI Kit 1.0. Na Macu s Apple Silicon môžeš aplikáciu vyvíjať a testovať lokálne.

## Stiahnuť najnovšiu verziu

[**Inštalátor pre Windows x64**](https://github.com/ggxc3/collector/releases/latest/download/Collector-Setup.exe) · [Windows bez inštalácie](https://github.com/ggxc3/collector/releases/latest/download/Collector-Windows-x64.zip) · [Všetky vydania](https://github.com/ggxc3/collector/releases)

Vyber si jeden balík podľa zariadenia. Každý obsahuje 100mscript s filtrami a XML → CSV. Na stiahnutie ani na aktualizácie od verzie 0.1.2 nepotrebuješ účet GitHub.

**Ak verzia 0.1.0 alebo 0.1.1 pýta prihlásenie ku GitHubu**, zatvor Collector aj oba nástroje. Vo Windows znova spusti najnovší inštalátor bez odinštalovania pôvodnej verzie. Pri prenosnej verzii rozbaľ celý nový ZIP do nového priečinka a spúšťaj Collector z neho. Tento ručný krok stačí urobiť raz.

**Windows s inštalátorom.** Spusti `Collector-Setup.exe`. Po dokončení stačí ponuka **Štart → Collector**. Inštalátor môžeš zo Stiahnutých súborov odstrániť. Všetky súbory programu sú v priečinku používateľa. Otvoríš ho cez Win + R zadaním `%LOCALAPPDATA%\sk.ggxc3.collector`.

```text
sk.ggxc3.collector\
  Collector.exe     spúšťač, na ktorý vedie odkaz v ponuke Štart
  Tools\            pôvodné verzie pribalených nástrojov
  installed\        aktualizácie a staršie verzie stiahnuté na porovnanie
```

Pri ďalšom spustení ten istý odkaz otvorí aktualizovanú verziu. Predchádzajúcu verziu si môžeš vybrať iba pri nástrojoch na ploche. Program odinštaluješ cez Nastavenia → Aplikácie. Stiahnuté verzie v `installed` ostanú zachované aj pre prenosnú kópiu na rovnakom účte.

**Windows bez inštalácie.** Rozbaľ ZIP napríklad do `C:\Collector`. Spúšťaj `C:\Collector\Collector.exe`. Ponechaj pri ňom priečinok `Tools`. Samotný ZIP môžeš vymazať. Aktualizácie sa ukladajú do rovnakého používateľského priečinka `installed` ako pri inštalátore. Rozbalený priečinok je potrebný aj po aktualizácii.

## Používanie

- **Kliknutie na ikonu** otvorí lokálnu aplikáciu aj bez internetu. Zelená šípka pri ikone aktualizuje iba danú aplikáciu. Oblak stiahne chýbajúcu aplikáciu.
- **Aktualizácie** zobrazia verzie, veľkosť a prípadnú chybu. Kontrola prebehne pri štarte, každé tri hodiny alebo cez F5. Samotné balíky sa sťahujú až po kliknutí.
- **Aktualizovať Collector** je vľavo dole vedľa čísla verzie. Collector ponúka iba novšie vydania. Kliknutím stiahneš overený balík a tlačidlom **Reštartovať Collector** ho otvoríš.
- Vedľa názvu nástroja vidíš jeho verziu. Pod ním sa každú minútu obnovuje údaj ako „pred 12 minútami“, „pred 3 hodinami“ alebo „pred 2 dňami“. Prejdi myšou nad ikonu a uvidíš presný miestny čas. Pri pribalenom nástroji ide o čas pribalenia, pri stiahnutom o čas inštalácie aktívnej verzie. Samotná kontrola verzií tento údaj nemení.
- **Esc** ťa vráti o krok späť. Klávesom Tab vyberieš ovládací prvok a Enter ho aktivuje.

## Ako porovnať dve verzie nástroja

Na ploche klikni na **číslo verzie** vedľa názvu aplikácie alebo v časti **Aktualizácie** klikni na **Verzie**. Zelená značka **Aktívna** ukazuje, čo sa spustí z plochy.

| Čo chceš urobiť | Ako na to |
|---|---|
| Otestovať staršie správanie | Pri staršej verzii klikni na **Otvoriť raz**. Ďalšie spustenie z plochy použije pôvodný výber. |
| Používať staršiu verziu dlhšie | Klikni na **Prepnúť** a potom na **Otvoriť**. Collector si výber zapamätá aj po reštarte. |
| Vrátiť sa k novšej | Pri novšej verzii klikni na **Vrátiť sa**. Na ploche môžeš použiť aj oranžovú šípku pri ikone. |

Ak staršia verzia chýba, po otvorení panelu Collector vyhľadá predchádzajúce stabilné vydanie pre tvoj systém. Ak je dostupné, klikni na **Stiahnuť**. Tým sa výber nezmení. Keď sú obe verzie v počítači, prepínanie funguje aj bez internetu. Ak je dostupná nová aktualizácia, prednosť na ploche má zelená šípka. Obidve lokálne verzie sú naďalej v paneli **Verzie**. Napríklad po aktualizácii z dvojice 0.4.0 a 0.5.0 na 0.6.0 môžeš porovnávať 0.5.0 a 0.6.0.

**Prepnutie platí od ďalšieho spustenia.** Rozbehnutá aplikácia zostane otvorená. Collector neobnovuje obsah súborov ani nastavenia. Pri porovnávaní použi rovnaký vstup a výsledky ulož do dvoch odlišných priečinkov.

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

Takýto nástroj môže byť samostatná aplikácia v Ruste. Nevyžaduje špeciálne knižnice ani spoločnú verziu GPUI. Stabilné vydanie s tagom `v1.2.3` pre Windows štandardne obsahuje `merac_1.2.3.exe`. Pre vlastné názvy alebo filtre v ZIP doplň pod daný záznam riadok s nastavením balíka.

```toml
windows = { asset = "Merac_{version}_windows_x64.zip", bin = "Merac.exe" }
```

ID používaj trvalé a malými písmenami bez medzier. Zmena v repozitári sa do nasadených verzií prenesie až vydaním nového Collectora.

## Aktualizácie a súkromie

Collector, 100mscript a XML → CSV používajú vlastné verejné GitHub Releases. Kontrola verzií aj sťahovanie začínajú bez prihlásenia. Ak pôvodný repozitár Collectora vráti HTTP 404 a máš výslovne nastavenú premennú `COLLECTOR_GITHUB_TOKEN`, Collector zopakuje požiadavku s týmto tokenom. Táto možnosť je určená len na prístup k súkromnej kópii v `ggxc3/collector` s oprávnením **Contents / Read**. Iným repozitárom sa token neposiela. Prístupové údaje do aplikácie nevkladaj.

Workflow **Release (semver)** publikuje vydanie v repozitári, v ktorom ho spustíš. Jeho viditeľnosť platí pre kód aj vydania. Ak chceš distribuovať podpísané balíky cez samostatný verejný repozitár, nastav pred zostavením `COLLECTOR_RELEASE_REPO` na `vlastnik/baliky` v Settings → Secrets and variables → Actions → Variables. Tým zmeníš zdroj aktualizácií v danej zostave. Do samostatného repozitára treba ešte publikovať schválené balíky a podpisy s rovnakým tagom. Overovanie podpisu Collectora ostane zapnuté.

Každý nový balík musí obsahovať SHA-256 v [metadátach GitHubu](https://docs.github.com/en/rest/releases/assets). Všetky tri vlastné aplikácie vyžadujú aj podpis Ed25519. Výnimkou sú presne určené odtlačky štyroch starších balíkov vydaných pred zavedením podpisov. Patria sem 100mscript 0.4.0 pre Windows a macOS a XML → CSV 0.2.0 a 0.1.1 pre Windows. Pri pridanej aplikácii bez `key` je zdrojom dôvery GitHub a kontroluje sa iba SHA-256. Pre novú aplikáciu odporúčam zapnúť aj podpisovanie.

1. Jednorazovo spusti `python3 scripts/setup-signing.py vlastnik/merac` s OpenSSL 3+ a GitHub CLI. Skript uloží súkromný kľúč iba do Actions secret `COLLECTOR_SIGNING_KEY` daného repozitára. Existujúci kľúč neprepíše.
2. Verejný kľúč z výstupu zapíš do `key` daného záznamu. Kľúče pre vstavané aplikácie už sú nastavené.
3. Vydanie podpíš na Linuxe podľa [workflow](.github/workflows/release.yml) skriptom [sign.sh](scripts/sign.sh). Ku každému balíku prilož `.sig` s podpisom výstupu `shasum -a 256` pre samotný názov balíka.

Každá verzia sa rozbalí do vlastného priečinka. Až po kontrole balíka a spustiteľného súboru Collector atomicky zmení aktívnu verziu. Rozbehnutá aplikácia môže dokončiť prácu. Pred prepnutím alebo jednorazovým otvorením stiahnutej verzie sa opäť skontroluje odtlačok jej spustiteľného súboru.

Samotný Collector sa aktualizuje iba na vyššiu verziu. Spúšťač počká na potvrdenie, že nové vydanie otvorilo okno. Ak sa prvé spustenie nepodarí, zostane dostupná funkčná verzia. Po úspešnom otvorení okna sa záznam na obnovu odstráni. Výber verzií nástrojov ostane zachovaný.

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

GitHub Actions testuje a zostavuje aplikácie iba pre Windows x64. Lokálne vo Windows použi `cargo build --release --locked`. Voliteľné sieťové testy cez `cargo test --locked -- --ignored` na oboch systémoch overujú balíky pre Windows v dočasnom priečinku. Pri oboch nástrojoch otestujú aj prepnutie na predchádzajúcu verziu a návrat na novšiu. Stiahnuté EXE nespúšťajú.

Na Macu použi na vývoj `cargo run --locked` a `cargo test --locked`. Na otestovanie s nástrojmi nastav `COLLECTOR_TOOLS` na priečinok s lokálnymi zostavami. Voliteľne spusti `bash scripts/package-macos.sh` s cestami k `100mscript.app` a `XmlToCsv.app` ako argumentmi. Vznikne lokálny balík `target/release/Collector.app` a ZIP v `target/dist`. GitHub tieto balíky pre Mac nevydáva.

### Vydať novú verziu

1. Na GitHube otvor [Actions → Release (semver)](https://github.com/ggxc3/collector/actions/workflows/release.yml), klikni na **Run workflow** a vyber vetvu `main`.
2. Zvoľ `patch`, `minor`, `major` alebo zadaj vyššie číslo `X.Y.Z`. Počas zostavenia ponechaj vetvu `main` na tom istom commite. Pri súbežnej zmene sa vydanie zastaví pred odoslaním značky.
3. Workflow na Windows x64 otestuje aplikáciu, inštaláciu a odinštalovanie. Na Linuxe pripraví verziu, podpíše a skontroluje balíky, zapíše číslo verzie do `main` a vytvorí značku `vX.Y.Z`. V [Releases](https://github.com/ggxc3/collector/releases/latest) sa objaví nové vydanie s označením Latest. Odkazy na stiahnutie v úvode sa nemenia.

Inštalátor a prenosný ZIP dostanú rovnaké stabilné verzie nástrojov vybrané pri štarte vydania. Pre pôvodné 100mscript 0.4.0 a XML → CSV 0.2.0 používa [výber verzií](scripts/resolve-tools.py) otestované commity s novým GPUI. Pri novších vydaniach sa použije commit príslušnej značky. Neskoršiu samostatnú aktualizáciu nástroja ponúkne Collector aj bez nového vydania plochy.

Inštalátor `Collector-Setup.exe` a prenosný ZIP `Collector-Windows-x64.zip` majú stále názvy. Menší súbor `Collector_X.Y.Z.exe` slúži na aktualizáciu samotnej plochy. Všetky tri balíky majú podpisy Ed25519 v samostatných súboroch `.sig`. EXE nemá podpis Authenticode.

Na samostatné skúšobné zostavenie pre Windows s pevne vybranými commitmi slúži [Offline bundle](.github/workflows/offline.yml). Výsledný ZIP nájdeš v Artifacts daného behu. Číslo verzie a zoznam vydaní zostanú nezmenené.
