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

*Compressed Open Weights: saugokite modelių svorius be nuostolių, atkurkite tikslius baitus arba transliuokite juos tiesiai į GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Greita pradžia](#quick-start)** • **[Diegimas](#install)** • **[CLI](#command-line)** • **[Biblioteka](#library)** • **[Tiesiai į GPU](#direct-to-gpu)** • **[Našumo testai](#benchmarks)** • **[Prisidėjimas](#contributing)** • **[Licencija](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • **Lietuvių** • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Visos kalbos](../languages.md)

</div>

<a id="introduction"></a>
## Įvadas

Modelių svorių failai yra dideli, o įrenginys, laikantis kelis kontrolinius taškus, tikslinimus
ir kvantuotus variantus, didžiąją disko dalį išnaudoja baitams, kurie kartojasi arba neša mažai
informacijos. COW (Compressed Open Weights) yra Rust biblioteka ir komandų eilutės įrankis
`cowctl`, kuris saugo šiuos failus kompaktiškoje pagal turinį adresuojamoje saugykloje ir grąžina
juos **baitas į baitą**.

- **Be nuostolių.** Kiekvienas iš saugyklos atkurtas failas yra identiškas įkeltam failui.
  Viso failo BLAKE3 maiša užfiksuojama įkėlimo metu ir tikrinama per kiekvieną atkūrimą ir kiekvieną
  srautą.
- **Tik lokaliai.** Saugykla yra paprastų failų katalogas. COW neatidaro tinklo jungčių ir nieko
  nesisiunčia.
- **Klaidos atveju užsidaro.** Trūkstamas blobas, sugadintas segmentas, bloga kontrolinė suma ar
  maišos neatitikimas yra klaida, o ne tylus pakeitimas. Atkūrimas rašo į laikiną failą ar katalogą
  ir pervadina jį į vietą tik po patikros.
- **Išskleistos kopijos nereikia.** Tuos pačius patikrintus baitus galima transliuoti vartotojui
  (`cowctl tree-cat` arba Rust transliavimo API), kad išvadų variklis galėtų įkelti svorius
  tiesiai į GPU atmintį, pirma nerašydamas išskleistos kopijos į diską.

<a id="highlights"></a>
## Pagrindinės savybės

- Tikslus identiškų tensorių dedublikavimas tarp failų, kontrolinių taškų ir modelių.
- Dtype atpažįstantis skaidymas į baitų plokštumas ir entropijos kodavimas (rANS) BF16, F16, F32 ir
  kitiems daugiabaičiams dtype; konteksto modeliu pagrįstas kodavimas BF16 matricoms.
- Veikia su bet kuriuo failu: safetensors failai skaidomi pagal tensorius, viskas kita (GGUF,
  JSON, tokenizeriai, tekstas) saugoma kaip vienas segmentas.
- Ištisi katalogų medžiai su simbolinėmis nuorodomis ir leidimais, pavyzdžiui, Hugging Face
  talpyklos išdėstymas.
- Lygiagretus įkėlimas ir atkūrimas su konfigūruojamu atminties biudžetu.
- Išskleidimo, redagavimo, perpakavimo ir atleidimo darbo eiga darbo kopijoms.
- Transliavimo API, kuris patikrina kiekvieną segmentą, prieš išduodamas jo baitus.
- vLLM įkėlimo formato papildinys (`--load-format cow`), sukurtas ant transliavimo kelio.

<a id="quick-start"></a>
## Greita pradžia

```bash
# 1. Sukompiliuokite
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Įkelkite katalogų medį (modelio aplanką, Hugging Face talpyklą, bet ką)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Peržiūrėkite, kas saugoma
cowctl "$STORE" tree-ls my-models

# 4. Transliuokite vieną saugomą failą ir palyginkite su originalu
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Išskleiskite visą medį (kiekvienas failas patikrinamas prieš pervadinant į vietą)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Įkėlimas tik skaito šaltinį; jis niekada jo nekeičia ir nepašalina. Originalus ištrinkite patys,
kai būsite patenkinti saugykla, arba naudokite `tree-release` išskleistai kopijai, kad ją vėl
pašalintumėte po to, kai ji buvo patikrinta su saugykla.

<a id="install"></a>
## Diegimas

Reikalingas stabilus Rust įrankių rinkinys.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Norėdami naudoti COW iš kito Rust projekto, pridėkite priklausomybę nuo crate `cow` iš `crates/cow`.

vLLM papildinys yra paprastas Python:

```bash
pip install ./python
```

Žr. [Tiesiai į GPU](../direct-to-gpu.md), kaip įdiegti papildinį be pip.

<a id="command-line"></a>
## Komandų eilutė

`cowctl <store-dir> <command> <args...>`

| Komanda | Paskirtis |
|---|---|
| `tree-ingest <name> <dir>` | išsaugoti katalogų medį |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | atkurti medį, pasirinktinai dalinai |
| `tree-cat <name> <relpath>` | transliuoti vieną saugomą failą į stdout |
| `tree-ls <name>` | išvardyti failus ir simbolines nuorodas |
| `tree-has <name>` | baigiasi 0, kai medis saugomas, kitaip 4 |
| `tree-status <dest>` | išskleisto medžio būsena clean / modified / repacked |
| `tree-repack <dest>` | išsaugoti išskleistame medyje atliktus pakeitimus |
| `tree-release <dest>` | ištrinti išskleistą medį, kuris saugiai išsaugotas |
| `file-ingest <name> <path>` | išsaugoti vieną failą |
| `file-extract <name> <dest-dir>` | atkurti vieną failą |

Išėjimo kodai: 0 sėkmė, 1 klaida, 3 atsisakyta, 4 nesaugoma. Pilna nuoroda:
[docs/cli.md](../cli.md).

<a id="library"></a>
## Biblioteka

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

Crate taip pat teikia atskirų failų įkėlimą, išskleidimą, perpakavimą ir atleidimą,
atitinkamas ištisų medžių operacijas, patikrintą transliavimą (`stream_tree_file`,
`stream_safetensors`) ir aptikimą tik pagal antraštę (`safetensors_header`). Žr.
[docs/library.md](../library.md).

<a id="direct-to-gpu"></a>
## Tiesiai į GPU

Išvadų variklis paprastai skaito svorių failus iš disko, todėl suspaustą saugyklą pirma tenka
išpakuoti į antrą pilną kopiją. COW vietoj to gali transliuoti kiekvieno failo patikrintus baitus
failo tvarka, po vieną tensorių, tam, kas juos įkelia į įrenginį. Niekas neišskleidžiama, diskas
nenaudojamas du kartus, o šaltas paleidimas nelaukia išpakavimo žingsnio.

Saugykloje yra vLLM papildinys, kuris tai daro:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Nuoseklus aprašas, Rust aprašas kitiems varikliams ir trikčių šalinimo lentelė pateikti
[docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>
## Kaip tai veikia

1. **Segmentavimas.** Safetensors failas skaidomas į antraštę, kiekvieną tensorių ir bet kokį
   užpildą ar baigiamuosius baitus. Didesni nei 16 MiB tensoriai pjaustomi gabalais eilučių
   ribose. Failas, kuris nėra safetensors, yra vienas netipizuotas segmentas.
2. **Tikslus dedup.** Kiekvieno segmento maiša skaičiuojama BLAKE3. Segmentas, jau esantis
   saugykloje (tie patys baitai, tas pats dtype), nerašomas iš naujo, nei tarp failų, nei tarp medžių.
3. **Skaidymas į plokštumas.** Daugiabaičiai dtype skaidomi į baitų plokštumas, kad mažos
   entropijos laukai (BF16 ir F32 eksponentės) būtų atskirti nuo triukšmingų mantisos bitų.
4. **Entropijos kodavimas.** Plokštumos koduojamos keturių juostų statinės lentelės rANS koduotuvu
   arba paliekamos kaip saugomi baitai. BF16 matricos naudoja konteksto modelį: eksponentės
   plokštuma koduojama pagal eilutės mastelio intervalą, o ženklo ir mantisos plokštuma
   pagal eksponentės reikšmę.
5. **Patikra.** Blobai turi kontrolinę sumą, manifestai turi kontrolinę sumą, kiekvienas
   dekoduotas segmentas lyginamas su užfiksuota maiša, o kiekvienas atkurtas ar transliuotas failas
   lyginamas su viso failo BLAKE3 maiša. Išsamiau: [docs/format.md](../format.md).

<a id="benchmarks"></a>
## Našumo testai

Sutaupymas priklauso nuo turinio. Tipiniai rezultatai be nuostolių pagal dtype: BF16 svoriai sutaupo
apie 34%, FP8 (E4M3) apie 17-18%, F32 kontroliniai taškai apie 19%, supakuotas FP4 ir
GGUF kvantuoti failai apie 3-5%, o tarp kontrolinių taškų bendri tensoriai saugomi vieną
kartą. Mišri kelių šimtų GB kolekcija, kurioje daug modelių dalijasi tensoriais, iš viso sutaupė
apie 29%. Metodas, pastabos ir atkūrimo komandos:
[docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>
## Saugos modelis

- Šaltiniai įkėlimo metu atidaromi tik skaitymui.
- Kiekvienas įrašas į saugyklą ar paskirties vietą eina per laikiną failą, kuris fsync ir
  pervadinamas į vietą; nepavykus nieko nelieka.
- Išskleidimas atsisako rašyti į netuščią paskirties vietą.
- Atleidimas ir perpakavimas atsisako veikti, kai negali įrodyti, kad saugykloje yra atitinkami
  baitai, ir nurodo, koks failas juos sustabdė.
- Medžio keliai ir simbolinių nuorodų tikslai patikrinami; nuorodos turi būti santykinės ir likti
  medžio viduje, o įrenginių mazgai, socketai ir fifo atmetami.
- Srautai galioja tik tada, jei iškvietimas grąžina sėkmę. Vartotojas turi atmesti viską, ką gavo,
  kai srautas praneša apie klaidą.
- Nėra prieigos prie tinklo ir nieko automatiškai nesisiunčia.

<a id="documentation"></a>
## Dokumentacija

| Dokumentas | Turinys |
|---|---|
| [docs/format.md](../format.md) | saugyklos struktūra, manifestai, medžio įrašai, versijavimas |
| [docs/cli.md](../cli.md) | `cowctl` žinynas |
| [docs/library.md](../library.md) | Rust API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | tiesioginių į GPU paleidimų kūrimas |
| [docs/benchmarks.md](../benchmarks.md) | rezultatai ir atkūrimas |
| [docs/languages.md](../languages.md) | vertimai |

<a id="contributing"></a>
## Prisidėjimas

Pranešimai apie klaidas (issues) ir sujungimo užklausos (pull requests) laukiami. Pakeitimus laikykite mažus ir
tikslingus, pridėkite testus, naudojančius tik sintetinius duomenis, ir įsitikinkite, kad `cargo fmt`,
`cargo clippy` ir testų rinkinys praeina. Nedėkite tikrų modelių svorių ar privačių duomenų
į testus, pranešimus apie klaidas ar sujungimo užklausas.

<a id="license"></a>
## Licencija

Dviguba licencija: AGPL-3.0-only arba komercinė licencija (žr.
[LICENSE](../../LICENSE) ir [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Komercines licencijas išduoda
Chiron Courseworks (https://chironcourseworks.com).
