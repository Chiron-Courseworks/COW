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

*Compressed Open Weights: tárold a modellsúlyokat veszteségmentesen, állítsd vissza a pontos bájtokat, vagy streameld őket közvetlenül a GPU-ra.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Gyors kezdés](#quick-start)** • **[Telepítés](#install)** • **[CLI](#command-line)** • **[Könyvtár](#library)** • **[Közvetlenül a GPU-ra](#direct-to-gpu)** • **[Teljesítménymérések](#benchmarks)** • **[Közreműködés](#contributing)** • **[Licenc](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • **Magyar** • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Minden nyelv](../languages.md)

</div>

<a id="introduction"></a>
## Bevezetés

A modellsúly-fájlok nagyok, és egy olyan gép, amely több checkpointot, finomhangolt és
kvantált változatot tárol, a lemezének nagy részét ismétlődő vagy kevés információt hordozó
bájtokra fordítja. A COW (Compressed Open Weights) egy Rust-könyvtár és egy parancssori
eszköz, a `cowctl`, amely ezeket a fájlokat tömör, tartalomcímzett tárolóban őrzi, és
**bájtra pontosan** adja vissza.

- **Veszteségmentes.** A tárolóból visszaállított minden fájl azonos a betöltött fájllal. A teljes
  fájl BLAKE3 hash-ét a betöltéskor rögzíti a rendszer, és minden visszaállításnál és minden
  streamnél ellenőrzi.
- **Csak helyi.** A tároló egyszerű fájlok könyvtára. A COW nem nyit hálózati kapcsolatot,
  és semmit nem tölt le.
- **Hiba esetén zár.** A hiányzó blob, a sérült szegmens, a hibás ellenőrzőösszeg vagy a hash-eltérés
  hiba, soha nem néma helyettesítés. A visszaállítás ideiglenes fájlba vagy könyvtárba ír, és csak
  az ellenőrzés után nevezi át a helyére.
- **Nincs szükség kicsomagolt másolatra.** Ugyanezek az ellenőrzött bájtok streamelhetők egy
  fogyasztónak (`cowctl tree-cat` vagy a Rust streaming API), így egy inferenciamotor a súlyokat
  közvetlenül a GPU-memóriába töltheti anélkül, hogy előbb kitömörített másolatot írna a lemezre.

<a id="highlights"></a>
## Főbb jellemzők

- Azonos tenzorok pontos deduplikációja fájlok, checkpointok és modellek között.
- Dtype-tudatos bájtsíkokra bontás és entrópiakódolás (rANS) BF16, F16, F32 és más többbájtos
  dtype-okhoz; kontextusmodellezett kódolás BF16 mátrixokhoz.
- Bármely fájllal működik: a safetensors fájlok tenzoronként kerülnek felosztásra, minden más (GGUF,
  JSON, tokenizerek, szöveg) egyetlen szegmensként tárolódik.
- Teljes könyvtárfák, szimbolikus linkekkel és jogosultságokkal együtt, például egy Hugging Face
  gyorsítótár-szerkezet.
- Párhuzamos betöltés és visszaállítás konfigurálható memóriakerettel.
- Kicsomagolási, szerkesztési, újracsomagolási és felszabadítási munkafolyamat a munkapéldányokhoz.
- Streaming API, amely minden szegmenst ellenőriz, mielőtt a bájtjait kibocsátaná.
- Egy vLLM betöltésiformátum-bővítmény (`--load-format cow`), amely a streaming útvonalra épül.

<a id="quick-start"></a>
## Gyors kezdés

```bash
# 1. Fordítás
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Könyvtárfa betöltése (modellmappa, Hugging Face gyorsítótár, bármi)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. A tárolt tartalom megtekintése
cowctl "$STORE" tree-ls my-models

# 4. Egy tárolt fájl streamelése és összehasonlítása az eredetivel
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. A teljes fa kicsomagolása (minden fájlt ellenőriz a helyére nevezés előtt)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

A betöltés csak olvassa a forrást; soha nem módosítja és nem távolítja el. Az eredeti fájlokat
magad töröld, ha elégedett vagy a tárolóval, vagy használd a `tree-release` parancsot egy kicsomagolt
másolaton, hogy azt a tárolóval való ellenőrzés után ismét eltávolítsd.

<a id="install"></a>
## Telepítés

Stabil Rust eszközlánc szükséges.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

A COW másik Rust-projektből való használatához add függőségként a `cow` crate-et a `crates/cow` helyről.

A vLLM-bővítmény sima Python:

```bash
pip install ./python
```

A bővítmény pip nélküli telepítéséhez lásd a [Közvetlenül a GPU-ra](../direct-to-gpu.md) részt.

<a id="command-line"></a>
## Parancssor

`cowctl <store-dir> <command> <args...>`

| Parancs | Cél |
|---|---|
| `tree-ingest <name> <dir>` | könyvtárfa tárolása |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | fa újraépítése, szükség esetén részlegesen |
| `tree-cat <name> <relpath>` | egy tárolt fájl streamelése a szabványos kimenetre |
| `tree-ls <name>` | fájlok és szimbolikus linkek listázása |
| `tree-has <name>` | 0-val lép ki, ha a fa tárolva van, különben 4-gyel |
| `tree-status <dest>` | egy kicsomagolt fa clean / modified / repacked állapota |
| `tree-repack <dest>` | a kicsomagolt fán végzett módosítások tárolása |
| `tree-release <dest>` | biztonságosan tárolt, kicsomagolt fa törlése |
| `file-ingest <name> <path>` | egy fájl tárolása |
| `file-extract <name> <dest-dir>` | egy fájl visszaállítása |

Kilépési kódok: 0 siker, 1 hiba, 3 elutasítva, 4 nincs tárolva. Teljes referencia:
[docs/cli.md](../cli.md).

<a id="library"></a>
## Könyvtár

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

A crate emellett kínálja az egyes fájlok betöltését, kicsomagolását, újracsomagolását és
felszabadítását, a teljes fákra vonatkozó megfelelőket, az ellenőrzött streamelést
(`stream_tree_file`, `stream_safetensors`) és a csak fejlécre épülő feltárást
(`safetensors_header`). Lásd: [docs/library.md](../library.md).

<a id="direct-to-gpu"></a>
## Közvetlenül a GPU-ra

Az inferenciamotor általában a lemezről olvassa a súlyfájlokat, ami azt jelenti, hogy a tömörített
tárolót előbb egy második, teljes másolatba kell kicsomagolni. A COW ehelyett az egyes fájlok
ellenőrzött bájtjait fájlsorrendben, egyszerre egy tenzort streamelheti ahhoz, ami feltölti őket
az eszközre. Semmi nem kerül kicsomagolásra, a lemezt nem használja kétszer, és a hidegindítás nem
vár kicsomagolási lépésre.

A tárhely tartalmaz egy vLLM-bővítményt, amely ezt végzi:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

A lépésről lépésre útmutató, a Rust-recept más motorokhoz és a hibaelhárítási táblázat a
[docs/direct-to-gpu.md](../direct-to-gpu.md) fájlban található.

<a id="how-it-works"></a>
## Hogyan működik

1. **Szegmentálás.** A safetensors fájl a fejlécre, az egyes tenzorokra, valamint az esetleges
   kitöltésre és záró bájtokra oszlik. A 16 MiB-nál nagyobb tenzorok sorhatárokon darabokra
   vágódnak. A nem safetensors fájl egyetlen típus nélküli szegmens.
2. **Pontos dedup.** Minden szegmens BLAKE3 hash-t kap. A tárolóban már meglévő szegmenst
   (azonos bájtok, azonos dtype) nem írja újra, fájlokon és fákon át sem.
3. **Síkokra bontás.** A többbájtos dtype-ok bájtsíkokra oszlanak, így az alacsony entrópiájú
   mezők (BF16 és F32 kitevők) elválnak a zajos mantisszabitektől.
4. **Entrópiakódolás.** A síkokat négysávos, statikus táblás rANS kódoló kódolja, vagy tárolt
   bájtként marad. A BF16 mátrixok kontextusmodellt használnak: a kitevősíkot soronkénti
   skálakosár szerint, az előjel- és mantisszasíkot kitevőérték szerint kódolja.
5. **Ellenőrzés.** A blobok ellenőrzőösszeget hordoznak, a manifestek ellenőrzőösszeget hordoznak,
   minden dekódolt szegmenst összevet a rögzített hash-ével, és minden visszaállított vagy
   streamelt fájlt összevet a teljes fájl BLAKE3 hash-ével. Részletek: [docs/format.md](../format.md).

<a id="benchmarks"></a>
## Teljesítménymérések

A megtakarítás a tartalomtól függ. Tipikus veszteségmentes eredmények dtype szerint: a BF16 súlyok
nagyjából 34%-ot, az FP8 (E4M3) 17-18%-ot, az F32 checkpointok 19%-ot, a csomagolt FP4 és a
GGUF-kvantált fájlok 3-5%-ot takarítanak meg, a checkpointok között megosztott tenzorok pedig
egyszer kerülnek tárolásra. Egy több száz GB-os vegyes gyűjtemény, amelyben sok modell osztozik
tenzorokon, összességében nagyjából 29%-ot takarított meg. Módszer, megjegyzések és
reprodukciós parancsok: [docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>
## Biztonsági modell

- A forrásokat a betöltés során csak olvasásra nyitja meg.
- A tárolóba vagy célhelyre irányuló minden írás ideiglenes fájlon keresztül történik, amelyet
  fsync-el és a helyére nevez; hiba esetén semmi nem marad hátra.
- A kicsomagolás megtagadja az írást nem üres célhelyre.
- A felszabadítás és az újracsomagolás megtagadja a műveletet, ha nem tudja bizonyítani, hogy a
  tároló tartalmazza az érintett bájtokat, és megnevezi azt a fájlt, amely megállította.
- A fa útvonalait és a szimbolikus linkek céljait ellenőrzi; a linkeknek relatívnak kell lenniük és a
  fán belül kell maradniuk, az eszközcsomópontokat, socketeket és fifókat elutasítja.
- A stream csak akkor érvényes, ha a hívás sikerrel tér vissza. A fogyasztónak el kell dobnia mindent,
  amit kapott, ha a stream hibát jelez.
- Nincs hálózati hozzáférés, és semmit nem tölt le automatikusan.

<a id="documentation"></a>
## Dokumentáció

| Dokumentum | Tartalom |
|---|---|
| [docs/format.md](../format.md) | tárolóelrendezés, manifestek, fabejegyzések, verziózás |
| [docs/cli.md](../cli.md) | `cowctl` referencia |
| [docs/library.md](../library.md) | Rust API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | közvetlenül a GPU-ra induló indítások összeállítása |
| [docs/benchmarks.md](../benchmarks.md) | eredmények és reprodukció |
| [docs/languages.md](../languages.md) | fordítások |

<a id="contributing"></a>
## Közreműködés

A hibajelentéseket (issue) és a pull requesteket szívesen fogadjuk. Tartsd a változtatásokat kicsinek és
fókuszáltnak, adj hozzá kizárólag szintetikus adatot használó teszteket, és győződj meg róla, hogy a
`cargo fmt`, a `cargo clippy` és a tesztkészlet sikeres. Ne tegyél valódi modellsúlyokat vagy privát
adatokat tesztekbe, hibajelentésekbe vagy pull requestekbe.

<a id="license"></a>
## Licenc

Kettős licenc: AGPL-3.0-only vagy kereskedelmi licenc (lásd:
[LICENSE](../../LICENSE) és [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. A kereskedelmi licenceket a
Chiron Courseworks állítja ki (https://chironcourseworks.com).
