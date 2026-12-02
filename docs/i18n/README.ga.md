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

*Compressed Open Weights: stóráil meáchain samhlacha gan chaillteanas, athchóirigh na bearta cruinne, nó sruthaigh go díreach chuig an GPU iad.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Tosú tapa](#quick-start)** • **[Suiteáil](#install)** • **[CLI](#command-line)** • **[Leabharlann](#library)** • **[Díreach chuig an GPU](#direct-to-gpu)** • **[Tagarmharcanna](#benchmarks)** • **[Rannchuidiú](#contributing)** • **[Ceadúnas](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • **Gaeilge** • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Gach teanga](../languages.md)

</div>

<a id="introduction"></a>
## Réamhrá

Is mór iad comhaid meáchan samhlacha, agus caitheann meaisín a choinníonn go leor seicphointí,
mionchoigeartuithe agus leaganacha chandamaithe an chuid is mó dá dhiosca ar bheart a athrá nó a
iompraíonn beagán faisnéise. Is leabharlann Rust agus uirlis líne ordaithe, `cowctl`, é COW
(Compressed Open Weights) a stórálann na comhaid sin i stór dlúth seolta-ar-ábhar agus a thugann
ar ais iad **beart ar bheart**.

- **Gan chaillteanas.** Tá gach comhad a athchóirítear ón stór comhionann leis an gcomhad a chuaigh
  isteach. Taifeadtar hais BLAKE3 an chomhaid iomláin ag am ionghlactha agus seiceáiltear é ar gach
  athchóiriú agus ar gach sruth.
- **Áitiúil amháin.** Is eolaire de chomhaid shimplí é stór. Ní osclaíonn COW aon naisc líonra agus
  ní íoslódálann sé tada.
- **Teipeann sé dúnta.** Is earráid é blob ar iarraidh, deighilt truaillithe, seiceshuim mhícheart nó
  neamhréir hais, agus ní ionadú ciúin é riamh. Scríobhann athchóiriú isteach i gcomhad nó eolaire
  sealadach agus athainmníonn sé ina áit é tar éis fíoraithe amháin.
- **Níl gá le cóip eastósctha.** Is féidir na beart fíoraithe céanna a shruthú chuig tomhaltóir
  (`cowctl tree-cat`, nó API sruthaithe Rust) ionas gur féidir le hinneall tátail meáchain a luchtú
  go díreach i gcuimhne an GPU gan cóip dhíchomhbhrúite a scríobh chuig an diosca ar dtús.

<a id="highlights"></a>
## Príomhghnéithe

- Dídhúbláil chruinn tensor comhionann ar fud comhad, seicphointí agus samhlacha.
- Roinnt ina phlána beart atá feasach ar dtype agus códú eantrópachta (rANS) do BF16, F16, F32 agus
  dtypes il-bheart eile; códú le samhail comhthéacs do mhaitrísí BF16.
- Oibríonn sé ar aon chomhad: roinntear comhaid safetensors in aghaidh an tensor, stóráiltear gach
  rud eile (GGUF, JSON, tokenizers, téacs) mar dheighilt amháin.
- Crainn eolairí iomlána, lena n-áirítear naisc shiombalacha agus ceadanna, mar shampla leagan
  amach taisce Hugging Face.
- Ionghlacadh agus athchóiriú comhthreomhar le buiséad cuimhne inchumraithe.
- Sreabhadh oibre eastósctha, eagarthóireachta, athphacála agus scaoilte do chóipeanna oibre.
- API sruthaithe a fhíoraíonn gach deighilt sula n-astaítear a bearta.
- Breiseán formáid luchtaithe vLLM (`--load-format cow`) atá bunaithe ar an gcosán sruthaithe.

<a id="quick-start"></a>
## Tosú tapa

```bash
# 1. Tóg
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Ionghlac crann eolaire (fillteán samhla, taisce Hugging Face, aon rud)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Scrúdaigh an méid atá stóráilte
cowctl "$STORE" tree-ls my-models

# 4. Sruthaigh comhad stóráilte amháin agus déan comparáid leis an mbunchomhad
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Eastósc an crann iomlán (fíoraítear gach comhad sula n-athainmnítear ina áit é)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Ní léann ionghlacadh ach an fhoinse; ní athraíonn ná ní bhaineann sé riamh í. Scrios na bunchomhaid
tú féin nuair a bheidh tú sásta leis an stór, nó úsáid `tree-release` ar chóip eastósctha chun é a
bhaint arís tar éis é a sheiceáil i gcoinne an stóir.

<a id="install"></a>
## Suiteáil

Teastaíonn slabhra uirlisí Rust cobhsaí.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Chun COW a úsáid ó thionscadal Rust eile, bí ag brath ar an crate `cow` i `crates/cow`.

Is Python simplí é an breiseán vLLM:

```bash
pip install ./python
```

Féach [Díreach chuig an GPU](../direct-to-gpu.md) chun an breiseán a shuiteáil gan pip.

<a id="command-line"></a>
## Líne ordaithe

`cowctl <store-dir> <command> <args...>`

| Ordú | Cuspóir |
|---|---|
| `tree-ingest <name> <dir>` | stóráil crann eolaire |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | atógáil crann, go páirteach más mian |
| `tree-cat <name> <relpath>` | sruthaigh comhad stóráilte amháin chuig stdout |
| `tree-ls <name>` | liostaigh comhaid agus naisc shiombalacha |
| `tree-has <name>` | scoir le 0 nuair atá an crann stóráilte, 4 seachas sin |
| `tree-status <dest>` | staid clean / modified / repacked crann eastósctha |
| `tree-repack <dest>` | stóráil athruithe a rinneadh ar chrann eastósctha |
| `tree-release <dest>` | scrios crann eastósctha atá stóráilte go sábháilte |
| `file-ingest <name> <path>` | stóráil comhad amháin |
| `file-extract <name> <dest-dir>` | athchóirigh comhad amháin |

Cóid scoir: 0 rath, 1 earráid, 3 diúltaithe, 4 gan stóráil. Tagairt iomlán:
[docs/cli.md](../cli.md).

<a id="library"></a>
## Leabharlann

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

Nochtann an crate freisin ionghlacadh, eastóscadh, athphacáil agus scaoileadh comhaid aonair,
na comhionanna do chrainn iomlána, sruthú fíoraithe (`stream_tree_file`, `stream_safetensors`)
agus fionnachtain ó chlár-roinn amháin (`safetensors_header`). Féach
[docs/library.md](../library.md).

<a id="direct-to-gpu"></a>
## Díreach chuig an GPU

Léann inneall tátail comhaid meáchan ón diosca de ghnáth, rud a chiallaíonn go gcaithfear an stór
comhbhrúite a dhíphacáil ina dara cóip iomlán ar dtús. Ina ionad sin, is féidir le COW bearta
fíoraithe gach comhaid a shruthú in ord an chomhaid, tensor amháin ag an am, chuig an rud a
uaslódálann chuig an ngléas iad. Ní eastósctar tada, ní úsáidtear an diosca faoi dhó, agus ní
fhanann tosú fuar le céim dhíphacála.

Seoltar breiseán vLLM leis an stór a dhéanann seo:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Tá an t-oideas céim ar chéim, an t-oideas Rust d'inneall eile agus tábla fadhbréitigh in
[docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>
## Conas a oibríonn sé

1. **Deighilt.** Roinntear comhad safetensors ina chlár-roinn, gach tensor, agus aon phadáil nó
   bearta tuislithe. Gearrtar tensors níos mó ná 16 MiB ina sraitheanna ag teorainneacha sraithe.
   Is deighilt amháin gan chineál é comhad nach safetensors é.
2. **Dídhúbláil chruinn.** Déantar gach deighilt a hashú le BLAKE3. Ní scríobhtar deighilt atá ann
   cheana sa stór (na bearta céanna, an dtype céanna) arís, ar fud comhad agus crann.
3. **Roinnt ina phlána.** Roinntear dtypes il-bheart ina bplána beart ionas go scartar réimsí
   íseal-eantrópachta (easpónaint BF16 agus F32) ó bhiteanna mantissa torannacha.
4. **Códú eantrópachta.** Códaítear plána le códóir rANS ceithre lána le tábla statach nó coinnítear
   mar bhearta stóráilte iad. Úsáideann maitrísí BF16 samhail comhthéacs: códaítear an plána
   easpónaint in aghaidh an bhosca scála sraithe agus an plána comhartha agus mantissa in aghaidh
   luach easpónaint.
5. **Fíorú.** Iompraíonn blobanna seiceshuim, iompraíonn manifests seiceshuim, déantar gach deighilt
   díchódaithe a chur i gcomparáid lena hais taifeadta agus déantar gach comhad athchóirithe nó
   sruthaithe a chur i gcomparáid lena hais BLAKE3 comhaid iomláin. Sonraí: [docs/format.md](../format.md).

<a id="benchmarks"></a>
## Tagarmharcanna

Braitheann an coigilteas ar an ábhar. Torthaí tipiciúla gan chaillteanas de réir dtype: sábhálann
meáchain BF16 thart ar 34%, FP8 (E4M3) thart ar 17-18%, seicphointí F32 thart ar 19%, FP4 pacáilte
agus comhaid chandamaithe GGUF thart ar 3-5%, agus stóráiltear tensors a roinntear idir seicphointí
uair amháin. Sábháil bailiúchán measctha de roinnt céad GB a roinneann a lán samhlacha tensors
eatarthu thart ar 29% san iomlán. Modh, rabhaidh agus orduithe atáirgthe:
[docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>
## Samhail sábháilteachta

- Osclaítear foinsí sa mhód léite amháin le linn ionghlactha.
- Téann gach scríobh chuig an stór nó chuig cinneadán trí chomhad sealadach a fsyncáiltear agus a
  athainmnítear ina áit; ar theip, ní fhágtar tada ina dhiaidh.
- Diúltaíonn eastóscadh scríobh isteach i gcinneadán neamh-fholamh.
- Diúltaíonn scaoileadh agus athphacáil gníomhú nuair nach féidir leo a chruthú go gcoinníonn an stór
  na bearta lena mbaineann, agus deir siad cén comhad a stop iad.
- Bailíochtaítear cosáin chrann agus spriocanna nasc siombalach; caithfidh naisc a bheith coibhneasta
  agus fanacht laistigh den chrann, agus diúltaítear nóid ghléasanna, soicéid agus fifos.
- Níl sruthanna bailí ach amháin má fhilleann an glao le rath. Caithfidh tomhaltóir gach rud a fuair
  sé a chaitheamh amach nuair a thuairiscíonn an sruth earráid.
- Níl aon rochtain líonra ann agus ní íoslódáiltear aon rud go huathoibríoch.

<a id="documentation"></a>
## Doiciméadacht

| Doiciméad | Ábhar |
|---|---|
| [docs/format.md](../format.md) | leagan amach an stóir, manifests, taifid chrainn, leaganú |
| [docs/cli.md](../cli.md) | tagairt `cowctl` |
| [docs/library.md](../library.md) | API Rust |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | seolta díreach chuig an GPU a thógáil |
| [docs/benchmarks.md](../benchmarks.md) | torthaí agus atáirgeadh |
| [docs/languages.md](../languages.md) | aistriúcháin |

<a id="contributing"></a>
## Rannchuidiú

Fáiltear roimh fhadhbanna (issues) agus iarratais tarraingthe (pull requests). Coinnigh na hathruithe beag agus
dírithe, cuir tástálacha leis nach n-úsáideann ach sonraí sintéiseacha, agus déan cinnte go n-éiríonn le
`cargo fmt`, `cargo clippy` agus an tsraith tástála. Ná cuir fíormheáchain samhlacha ná sonraí príobháideacha
isteach i dtástálacha, fadhbanna ná iarratais tarraingthe.

<a id="license"></a>
## Ceadúnas

Dé-cheadúnaithe faoi AGPL-3.0-only nó faoi cheadúnas tráchtála (féach
[LICENSE](../../LICENSE) agus [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Eisítear ceadúnais thráchtála trí
Chiron Courseworks (https://chironcourseworks.com).
