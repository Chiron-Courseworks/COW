<div align="center">
<pre>
 ██████╗ ██████╗ ██╗    ██╗
██╔════╝██╔═══██╗██║    ██║
██║     ██║   ██║██║ █╗ ██║
██║     ██║   ██║██║███╗██║
╚██████╗╚██████╔╝╚███╔███╔╝
 ╚═════╝ ╚═════╝  ╚══╝╚══╝ 
</pre>
</div>

<div align="center">

*Compressed Open Weights: tallenna mallipainot häviöttömästi, palauta täsmälleen samat tavut tai suoratoista ne suoraan GPU:lle.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Pikaopas](#quick-start)** • **[Asennus](#install)** • **[CLI](#command-line)** • **[Kirjasto](#library)** • **[Suoraan GPU:lle](#direct-to-gpu)** • **[Suorituskykytestit](#benchmarks)** • **[Osallistuminen](#contributing)** • **[Lisenssi](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • **Suomi** • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Kaikki kielet](../languages.md)

</div>

<a id="introduction"></a>
## Johdanto

Mallipainotiedostot ovat suuria, ja kone, jolla on useita tarkistuspisteitä, hienosäätöjä
ja kvantisoituja variantteja, kuluttaa suurimman osan levystään tavuihin, jotka toistuvat
tai sisältävät vain vähän informaatiota. COW (Compressed Open Weights) on Rust-kirjasto ja
komentorivityökalu `cowctl`, joka tallentaa nämä tiedostot tiiviiseen sisältöosoitteiseen
tallennustilaan ja palauttaa ne **tavu tavulta**.

- **Häviötön.** Jokainen tallennustilasta palautettu tiedosto on identtinen sinne
  viedyn tiedoston kanssa. Koko tiedoston BLAKE3-tiiviste tallennetaan sisäänluvussa, ja se
  tarkistetaan jokaisessa palautuksessa ja jokaisessa suoratoistossa.
- **Vain paikallinen.** Tallennustila on tavallisten tiedostojen hakemisto. COW ei avaa
  verkkoyhteyksiä eikä lataa mitään.
- **Epäonnistuu suljettuna.** Puuttuva blob, vioittunut segmentti, virheellinen tarkistussumma tai
  tiivisteen ristiriita on virhe, ei koskaan hiljainen korvaus. Palautus kirjoittaa väliaikaiseen
  tiedostoon tai hakemistoon ja uudelleennimeää sen paikalleen vasta varmennuksen jälkeen.
- **Purettua kopiota ei tarvita.** Samat varmennetut tavut voidaan suoratoistaa
  kuluttajalle (`cowctl tree-cat` tai Rustin suoratoisto-API), jolloin päättelymoottori voi
  ladata painot suoraan GPU-muistiin kirjoittamatta ensin purettua kopiota levylle.

<a id="highlights"></a>
## Pääominaisuudet

- Identtisten tensorien täsmällinen deduplikointi tiedostojen, tarkistuspisteiden ja mallien välillä.
- Tietotyyppitietoinen tasoihin jako tavuittain ja entropiakoodaus (rANS) BF16-, F16-, F32- ja
  muille usean tavun tietotyypeille; kontekstimallinnettu koodaus BF16-matriiseille.
- Toimii kaikille tiedostoille: safetensors-tiedostot jaetaan tensoreittain, kaikki muu (GGUF,
  JSON, tokenisoijat, teksti) tallennetaan yhtenä segmenttinä.
- Kokonaiset hakemistopuut, symbolisten linkkien ja oikeuksien kanssa, esimerkiksi Hugging Facen
  välimuistin rakenne.
- Rinnakkainen sisäänluku ja palautus säädettävällä muistibudjetilla.
- Työkopioiden purku-, muokkaus-, uudelleenpakkaus- ja vapautustyönkulku.
- Suoratoisto-API, joka varmentaa jokaisen segmentin ennen kuin sen tavut lähetetään.
- vLLM:n latausmuotolisäosa (`--load-format cow`), joka perustuu suoratoistopolkuun.

<a id="quick-start"></a>
## Pikaopas

```bash
# 1. Käännä
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Lue sisään hakemistopuu (mallikansio, Hugging Face -välimuisti, mikä tahansa)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Tarkista, mitä on tallennettu
cowctl "$STORE" tree-ls my-models

# 4. Suoratoista yksi tallennettu tiedosto ja vertaa sitä alkuperäiseen
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Pura koko puu (jokainen tiedosto varmennetaan ennen paikalleen nimeämistä)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Sisäänluku vain lukee lähdettä; se ei koskaan muokkaa tai poista sitä. Poista alkuperäiset
itse, kun olet tyytyväinen tallennustilaan, tai käytä `tree-release`-komentoa puretulle
kopiolle poistaaksesi sen uudelleen sen jälkeen, kun se on tarkistettu tallennustilaa vasten.

<a id="install"></a>
## Asennus

Vaatii vakaan Rust-työkaluketjun.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Jos haluat käyttää COW:ia toisesta Rust-projektista, lisää riippuvuudeksi crate `cow` hakemistosta `crates/cow`.

vLLM-lisäosa on pelkkää Pythonia:

```bash
pip install ./python
```

Katso [Suoraan GPU:lle](../direct-to-gpu.md), jos haluat asentaa lisäosan ilman pipiä.

<a id="command-line"></a>
## Komentorivi

`cowctl <store-dir> <command> <args...>`

| Komento | Tarkoitus |
|---|---|
| `tree-ingest <name> <dir>` | tallenna hakemistopuu |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | rakenna puu uudelleen, tarvittaessa osittain |
| `tree-cat <name> <relpath>` | suoratoista yksi tallennettu tiedosto vakiotulosteeseen |
| `tree-ls <name>` | luettele tiedostot ja symboliset linkit |
| `tree-has <name>` | päättyy koodiin 0, kun puu on tallennettu, muuten 4 |
| `tree-status <dest>` | puretun puun tila clean / modified / repacked |
| `tree-repack <dest>` | tallenna puretussa puussa tehdyt muutokset |
| `tree-release <dest>` | poista purettu puu, joka on turvallisesti tallennettu |
| `file-ingest <name> <path>` | tallenna yksi tiedosto |
| `file-extract <name> <dest-dir>` | palauta yksi tiedosto |

Poistumiskoodit: 0 onnistui, 1 virhe, 3 hylätty, 4 ei tallennettu. Täysi viite:
[docs/cli.md](../cli.md).

<a id="library"></a>
## Kirjasto

```rust
use cow::{ExtractOpts, Store};
use std::path::Path;

fn main() -> cow::Result<()> {
    let store = Store::open("/path/to/store")?;
    store.ingest_tree("my-models", Path::new("/path/to/models"))?;
    store.extract_tree("my-models", Path::new("/path/to/restored"), ExtractOpts::default())?;
    Ok(())
}
```

Crate tarjoaa myös yksittäisen tiedoston sisäänluvun, purun, uudelleenpakkauksen ja vapautuksen,
vastaavat toiminnot kokonaisille puille, varmennetun suoratoiston (`stream_tree_file`,
`stream_safetensors`) ja pelkkään otsakkeeseen perustuvan tunnistuksen (`safetensors_header`). Katso
[docs/library.md](../library.md).

<a id="direct-to-gpu"></a>
## Suoraan GPU:lle

Päättelymoottori lukee painotiedostot yleensä levyltä, mikä tarkoittaa, että pakattu
tallennustila on ensin purettava toiseksi täydeksi kopioksi. COW voi sen sijaan suoratoistaa
jokaisen tiedoston varmennetut tavut tiedoston järjestyksessä, yksi tensori kerrallaan,
sille, mikä lataa ne laitteelle. Mitään ei pureta, levyä ei käytetä kahdesti, eikä kylmäkäynnistys
odota purkuvaihetta.

Repositorio sisältää vLLM-lisäosan, joka tekee tämän:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Vaiheittainen ohje, Rust-ohje muille moottoreille ja vianmääritystaulukko ovat
tiedostossa [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>
## Miten se toimii

1. **Segmentointi.** Safetensors-tiedosto jaetaan otsakkeeseen, jokaiseen tensoriin sekä
   täytteeseen ja loppuun jääviin tavuihin. Yli 16 MiB:n tensorit leikataan paloiksi
   rivirajoilta. Tiedosto, joka ei ole safetensors, on yksi tyypitön segmentti.
2. **Täsmällinen dedup.** Jokaisesta segmentistä lasketaan BLAKE3-tiiviste. Segmenttiä, joka on
   jo tallennustilassa (samat tavut, sama tietotyyppi), ei kirjoiteta uudelleen, ei tiedostojen
   eikä puiden välillä.
3. **Tasoihin jako.** Usean tavun tietotyypit jaetaan tavutasoihin, jotta
   matalan entropian kentät (BF16- ja F32-eksponentit) erotetaan kohinaisista
   mantissabiteistä.
4. **Entropiakoodaus.** Tasot koodataan nelikaistaisella staattisen taulukon rANS-koodaajalla
   tai jätetään tallennetuiksi tavuiksi. BF16-matriisit käyttävät kontekstimallia: eksponenttitaso
   koodataan rivikohtaisen skaalan lokeron mukaan ja etumerkki- ja mantissataso
   eksponenttiarvon mukaan.
5. **Varmennus.** Blobeilla on tarkistussumma, manifesteilla on tarkistussumma, jokainen purettu
   segmentti verrataan sen tallennettuun tiivisteeseen ja jokainen palautettu tai suoratoistettu
   tiedosto verrataan sen koko tiedoston BLAKE3-tiivisteeseen. Lisätiedot: [docs/format.md](../format.md).

<a id="benchmarks"></a>
## Suorituskykytestit

Säästöt riippuvat sisällöstä. Tyypilliset häviöttömät tulokset tietotyypeittäin: BF16-painot säästävät
noin 34 %, FP8 (E4M3) noin 17-18 %, F32-tarkistuspisteet noin 19 %, pakattu FP4 ja
GGUF-kvantisoidut tiedostot noin 3-5 %, ja tarkistuspisteiden välillä jaetut tensorit tallennetaan
kerran. Usean sadan gigatavun sekakokoelma, jossa monet mallit jakavat tensoreita, säästi
noin 29 % kokonaisuudessaan. Menetelmä, huomautukset ja toistokomennot:
[docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>
## Turvallisuusmalli

- Lähteet avataan vain luku -tilassa sisäänluvun aikana.
- Jokainen kirjoitus tallennustilaan tai kohteeseen kulkee väliaikaisen tiedoston kautta, joka
  fsyncataan ja nimetään paikalleen; virhetilanteessa mitään ei jää jäljelle.
- Purku kieltäytyy kirjoittamasta ei-tyhjään kohteeseen.
- Vapautus ja uudelleenpakkaus kieltäytyvät toimimasta, jos ne eivät pysty todistamaan, että tallennustila
  sisältää kyseiset tavut, ja kertovat, mikä tiedosto pysäytti ne.
- Puun polut ja symbolisten linkkien kohteet validoidaan; linkkien on oltava suhteellisia ja pysyttävä
  puun sisällä, ja laitesolmut, pistokkeet (socket) ja fifot hylätään.
- Suoratoisto on kelvollinen vain, jos kutsu palauttaa onnistumisen. Kuluttajan on hylättävä
  kaikki vastaanottamansa, kun suoratoisto ilmoittaa virheestä.
- Verkkoyhteyttä ei ole, eikä mitään ladata automaattisesti.

<a id="documentation"></a>
## Dokumentaatio

| Dokumentti | Sisältö |
|---|---|
| [docs/format.md](../format.md) | tallennustilan rakenne, manifestit, puutietueet, versiointi |
| [docs/cli.md](../cli.md) | `cowctl`-viite |
| [docs/library.md](../library.md) | Rust-API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | suoraan GPU:lle -käynnistysten rakentaminen |
| [docs/benchmarks.md](../benchmarks.md) | tulokset ja toistaminen |
| [docs/languages.md](../languages.md) | käännökset |

<a id="contributing"></a>
## Osallistuminen

Ongelmailmoitukset (issues) ja vetopyynnöt (pull requests) ovat tervetulleita. Pidä muutokset pieninä ja
kohdennettuina, lisää testejä, jotka käyttävät vain synteettistä dataa, ja varmista, että `cargo fmt`,
`cargo clippy` ja testisarja läpäisevät. Älä sisällytä oikeita mallipainoja tai yksityistä dataa
testeihin, ongelmailmoituksiin tai vetopyyntöihin.

<a id="license"></a>
## Lisenssi

Kaksoislisensoitu: AGPL-3.0-only tai kaupallinen lisenssi (katso
[LICENSE](../../LICENSE) ja [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Kaupalliset lisenssit myöntää
Chiron Courseworks (https://chironcourseworks.com).
