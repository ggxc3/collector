# Collector

Desktopová plocha pre Windows x64 a Mac s Apple Silicon. V Ruste 1.100.1 s GPUI 0.3 a GPUI Kit 1.0.

- **Kliknutie na ikonu** otvorí lokálnu aplikáciu aj bez internetu. Zelená šípka pri ikone aktualizuje iba danú aplikáciu. Oblak stiahne chýbajúcu aplikáciu.
- **Aktualizácie** zobrazia verzie, veľkosť a prípadnú chybu. Kontrola prebehne pri štarte, každé tri hodiny alebo cez F5. Samotné balíky sa sťahujú až po kliknutí.
- **Aktualizovať Collector** je vľavo dole. Keď je dostupná nová verzia, kliknutie stiahne overený balík. Tlačidlom **Reštartovať Collector** ho otvoríš.
- Pri každom nástroji vidíš verziu a miestny dátum s časom. Pri predinštalovanej aplikácii ide o čas pribalenia, pri stiahnutej o čas inštalácie aktívnej verzie. Samotná kontrola verzií tento údaj nemení.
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

100mscript a XML → CSV používajú vlastné verejné GitHub Releases. Súkromný repozitár Collectora slúži pre jeho vlastné vydania. Používa sa prihlásený GitHub CLI v bežnom umiestnení alebo samostatná premenná prostredia `COLLECTOR_GITHUB_TOKEN` s prístupom **Contents / Read** len k tomuto repozitáru. Prístupové údaje do aplikácie nevkladaj. Bez tohto oprávnenia ostávajú dostupné lokálne aplikácie aj verejné aktualizácie.

Pre zákazníkov bez prístupu ku kódu môžeš pri zostavení nastaviť `COLLECTOR_RELEASE_REPO` na `vlastnik/baliky`. Vo workflow **Release (semver)** ide o premennú v Settings → Secrets and variables → Actions → Variables. Takáto zostava kontroluje verejné GitHub Releases vo zvolenom repozitári a naďalej vyžaduje pôvodný podpis Collectora. Workflow vždy publikuje súkromne. Ak sa rozhodneš balíky distribuovať verejne, do samostatného repozitára vlož len schválené EXE, ZIP a príslušné podpisy s rovnakým tagom. Rovnaký zdroj nastav už pri prvej zákazníckej zostave.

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
cargo test --locked github_download -- --ignored
```

Vyžaduje sa Xcode s Metal na Macu alebo Visual Studio Build Tools a Windows SDK vo Windows. Na Macu vytvorí `cargo run --features preview -- --preview` náhľady s ukážkovými verziami v `target/`. Priečinok pre stav a balíky možno pre testy presmerovať cez `COLLECTOR_HOME`. Inak je v `sk.ggxc3.collector` v Application Support alebo LocalAppData.

Vo Windows zostav `cargo build --release --locked`. Na Macu spusti `bash scripts/package-macos.sh` pre `target/release/Collector.app` a ZIP v `target/dist`. Voliteľne odovzdaj skriptu ako argumenty už zostavené balíky `100mscript.app` a `XmlToCsv.app` na prvé spustenie bez internetu. Pre vývoj možno cestu k priečinku Tools nastaviť v `COLLECTOR_TOOLS`.

Na prvú inštaláciu bez internetu spusti v súkromnom GitHub Actions [Offline bundle](.github/workflows/offline.yml) a vyber platformu. Stiahni výsledný ZIP z časti Artifacts. Vo Windows rozbaľ celý obsah a nechaj priečinok `Tools` vedľa `Collector.exe`. Na Macu otvor `Collector.app`. Zostavenie obsahuje 100mscript s filtrami a XML → CSV. Vytvorí iba balík na stiahnutie pre ľudí s prístupom k repozitáru. Nezvyšuje verziu ani nevydáva release.

Pre offline balík sú zdrojové verzie oboch nástrojov určené hodnotami `ref` v tomto workflow. Zmeň ich, ak chceš do nového ZIP-u pribaliť novšie verzie. Bežné aktualizácie aj pridávanie ďalších ikon cez `apps.toml` fungujú nezávisle od offline balíka.

GitHub Actions → **Release (semver)** na vetve main otestuje obe platformy, zvýši verziu, podpíše výsledky a vytvorí súkromné vydanie. Podpis aktualizácií je samostatný. Balík pre Mac má lokálny podpis bez notarizácie a EXE nemá podpis Authenticode.
