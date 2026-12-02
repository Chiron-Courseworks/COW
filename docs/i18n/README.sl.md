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

*Compressed Open Weights: uteži modelov shranjujte brez izgub, obnovite natančne iste bajte ali jih pretočite neposredno na GPE.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Hiter začetek](#quick-start)** • **[Namestitev](#install)** • **[CLI](#command-line)** • **[Knjižnica](#library)** • **[Neposredno na GPE](#direct-to-gpu)** • **[Primerjalni testi](#benchmarks)** • **[Prispevanje](#contributing)** • **[Licenca](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • **Slovenščina** • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Vsi jeziki](../languages.md)

</div>

<a id="introduction"></a>
## Uvod

Datoteke z utežmi modelov so velike, računalnik, ki hrani več kontrolnih točk (checkpointov),
fino prilagojenih (fine-tuned) in kvantiziranih različic, pa večino diska porabi za bajte, ki
se ponavljajo ali nosijo malo informacij. COW (Compressed Open Weights) je knjižnica v
Rustu in ukazna vrstica `cowctl`, ki te datoteke shranita v kompaktno shrambo, naslovljeno z
vsebino, in jih vrneta **bajt za bajtom**.

- **Brez izgub.** Vsaka datoteka, obnovljena iz shrambe, je enaka datoteki, ki je vanjo
  prišla. Zgoščena vrednost BLAKE3 celotne datoteke se zabeleži ob vnosu in preveri ob vsaki
  obnovitvi in vsakem pretoku.
- **Samo lokalno.** Shramba je imenik navadnih datotek. COW ne odpira omrežnih povezav in
  ničesar ne prenaša.
- **Varen odpoved (fail closed).** Manjkajoč blob, poškodovan segment, napačna kontrolna
  vsota ali neujemanje zgoščene vrednosti je napaka, nikoli tiha zamenjava. Obnovitev piše v
  začasno datoteko ali imenik in ju na končno mesto preimenuje šele po preverjanju.
- **Izvlečena kopija ni potrebna.** Iste preverjene bajte je mogoče pretakati porabniku
  (`cowctl tree-cat` ali pretočni API v Rustu), tako da lahko inferenčni pogon naloži uteži
  neposredno v pomnilnik GPE, ne da bi bilo treba na disk najprej zapisati razpakirano kopijo.

<a id="highlights"></a>
## Poudarki

- Natančna deduplikacija enakih tenzorjev med datotekami, kontrolnimi točkami in modeli.
- Razdelitev na bajtne ravnine glede na dtype in entropijsko kodiranje (rANS) za BF16, F16,
  F32 in druge večbajtne dtype; kontekstno modelirano kodiranje za matrike BF16.
- Deluje z vsako datoteko: datoteke safetensors se razdelijo po tenzorjih, vse drugo (GGUF,
  JSON, tokenizatorji, besedilo) se shrani kot en sam segment.
- Celotna drevesa imenikov, vključno s simbolnimi povezavami in dovoljenji, na primer
  postavitev predpomnilnika Hugging Face.
- Vzporeden vnos in obnovitev z nastavljivim proračunom pomnilnika.
- Potek dela za izvlek, urejanje, ponovno pakiranje in sprostitev delovnih kopij.
- Pretočni API, ki vsak segment preveri, preden so njegovi bajti oddani.
- Vtičnik za obliko nalaganja vLLM (`--load-format cow`), zgrajen na pretočni poti.

<a id="quick-start"></a>
## Hiter začetek

```bash
# 1. Gradnja
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Vnesite drevo imenikov (mapo modela, predpomnilnik Hugging Face, karkoli)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Preglejte, kaj je shranjeno
cowctl "$STORE" tree-ls my-models

# 4. Pretočite eno shranjeno datoteko in jo primerjajte z izvirnikom
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Izvlecite celotno drevo (vsaka datoteka je preverjena pred preimenovanjem na končno mesto)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Vnos vir samo bere; nikoli ga ne spreminja ali odstrani. Izvirnike izbrišite sami, ko ste s
shrambo zadovoljni, ali pa uporabite `tree-release` na izvlečeni kopiji, da jo po preverjanju
glede na shrambo spet odstranite.

<a id="install"></a>
## Namestitev

Zahteva stabilno orodno verigo Rust.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Če želite COW uporabljati iz drugega projekta v Rustu, dodajte odvisnost od crata `cow` v
`crates/cow`.

Vtičnik vLLM je navaden Python:

```bash
pip install ./python
```

Za namestitev vtičnika brez pip glejte [Neposredno na GPE](../direct-to-gpu.md).

<a id="command-line"></a>
## Ukazna vrstica

`cowctl <store-dir> <command> <args...>`

| Ukaz | Namen |
|---|---|
| `tree-ingest <name> <dir>` | shrani drevo imenikov |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | ponovno zgradi drevo, po želji delno |
| `tree-cat <name> <relpath>` | pretoči eno shranjeno datoteko na stdout |
| `tree-ls <name>` | izpiše datoteke in simbolne povezave |
| `tree-has <name>` | konča z 0, ko je drevo shranjeno, sicer s 4 |
| `tree-status <dest>` | stanje izvlečenega drevesa: clean / modified / repacked |
| `tree-repack <dest>` | shrani urejanja, opravljena v izvlečenem drevesu |
| `tree-release <dest>` | izbriše izvlečeno drevo, ki je varno shranjeno |
| `file-ingest <name> <path>` | shrani eno datoteko |
| `file-extract <name> <dest-dir>` | obnovi eno datoteko |

Izhodne kode: 0 uspeh, 1 napaka, 3 zavrnjeno, 4 ni shranjeno. Celoten opis:
[docs/cli.md](../cli.md).

<a id="library"></a>
## Knjižnica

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

Crate prav tako izpostavlja vnos, izvlek, ponovno pakiranje in sprostitev posamezne datoteke,
enakovredne funkcije za celotna drevesa, preverjeno pretakanje (`stream_tree_file`,
`stream_safetensors`) in odkrivanje samo iz glave (`safetensors_header`). Glejte
[docs/library.md](../library.md).

<a id="direct-to-gpu"></a>
## Neposredno na GPE

Inferenčni pogon običajno bere datoteke z utežmi z diska, kar pomeni, da je treba stisnjeno
shrambo najprej razpakirati v drugo polno kopijo. COW lahko namesto tega preverjene bajte
vsake datoteke pretaka po vrstnem redu v datoteki, tenzor za tenzorjem, kateri koli
komponenti, ki jih nalaga na napravo. Nič se ne izvleče, disk se ne uporablja dvakrat in
hladni zagon ne čaka na korak razpakiranja.

Repozitorij vsebuje vtičnik vLLM, ki to omogoča:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Postopek korak za korakom, recept v Rustu za druge pogone in tabela za odpravljanje težav so
v [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>
## Kako deluje

1. **Segmentacija.** Datoteka safetensors se razdeli na glavo, vsak tenzor ter morebitne
   zapolnilne ali končne bajte. Tenzorji, večji od 16 MiB, se razrežejo na kose na mejah
   vrstic. Datoteka, ki ni safetensors, je en sam netipiziran segment.
2. **Natančna deduplikacija.** Vsak segment se zgosti z BLAKE3. Segment, ki je že v shrambi
   (isti bajti, isti dtype), se ne zapiše znova, med datotekami in med drevesi.
3. **Razdelitev na ravnine.** Večbajtni dtype se razdelijo na bajtne ravnine, da se polja z
   nizko entropijo (eksponenti BF16 in F32) ločijo od šumnih bitov mantise.
4. **Entropijsko kodiranje.** Ravnine se kodirajo s štiripasovnim rANS kodirnikom s
   statično tabelo ali ostanejo kot shranjeni bajti. Matrike BF16 uporabljajo kontekstni
   model: ravnina eksponenta se kodira po predalu merila vrstice, ravnina predznaka in
   mantise pa po vrednosti eksponenta.
5. **Preverjanje.** Bloby imajo kontrolno vsoto, manifesti imajo kontrolno vsoto, vsak
   dekodirani segment se primerja z zabeleženo zgoščeno vrednostjo, vsaka obnovljena ali
   pretočena datoteka pa se primerja z zgoščeno vrednostjo BLAKE3 celotne datoteke.
   Podrobnosti: [docs/format.md](../format.md).

<a id="benchmarks"></a>
## Primerjalni testi

Prihranki so odvisni od vsebine. Tipični rezultati brez izgub po dtype: uteži BF16 prihranijo
približno 34 %, FP8 (E4M3) približno 17-18 %, kontrolne točke F32 približno 19 %, pakirane
datoteke FP4 in kvantizirane datoteke GGUF približno 3-5 %, tenzorji, ki si jih delijo
kontrolne točke, pa se shranijo enkrat. Mešana zbirka več sto GB, v kateri si veliko modelov
deli tenzorje, je skupno prihranila približno 29 %. Metoda, opozorila in ukazi za
ponovitev: [docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>
## Varnostni model

- Viri se med vnosom odpirajo samo za branje.
- Vsak zapis v shrambo ali na cilj poteka prek začasne datoteke, ki se fsync-a in preimenuje
  na končno mesto; ob napaki ne ostane nič.
- Izvlek zavrne pisanje v neprazen cilj.
- Sprostitev in ponovno pakiranje zavrneta delovanje, če ne moreta dokazati, da shramba
  vsebuje zadevne bajte, in povesta, katera datoteka ju je ustavila.
- Poti v drevesu in cilji simbolnih povezav se validirajo; povezave morajo biti relativne in
  ostati znotraj drevesa, vozlišča naprav, vtičnice in fifo pa se zavrnejo.
- Pretok je veljaven le, če klic vrne uspeh. Porabnik mora zavreči vse, kar je prejel, ko
  pretok sporoči napako.
- Omrežnega dostopa ni in nič se ne prenaša samodejno.

<a id="documentation"></a>
## Dokumentacija

| Dokument | Vsebina |
|---|---|
| [docs/format.md](../format.md) | postavitev shrambe, manifesti, zapisi dreves, različice |
| [docs/cli.md](../cli.md) | opis `cowctl` |
| [docs/library.md](../library.md) | API v Rustu |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | gradnja zagonov neposredno na GPE |
| [docs/benchmarks.md](../benchmarks.md) | rezultati in ponovitev |
| [docs/languages.md](../languages.md) | prevodi |

<a id="contributing"></a>
## Prispevanje

Issues in pull requesti so dobrodošli. Spremembe naj bodo majhne in osredotočene, dodajajte
teste, ki uporabljajo samo sintetične podatke, in poskrbite, da gredo skozi `cargo fmt`,
`cargo clippy` in testni nabor. V teste, issues ali pull requeste ne vključujte pravih uteži
modelov ali zasebnih podatkov.

<a id="license"></a>
## Licenca

Dvojna licenca: AGPL-3.0-only ali komercialna licenca (glejte
[LICENSE](../../LICENSE) in [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Komercialne licence izdaja
Chiron Courseworks (https://chironcourseworks.com).
