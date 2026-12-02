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

*Compressed Open Weights: deseu els pesos dels models sense pèrdua, restaureu els bytes exactes o transmeteu-los en flux directament a la GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Inici ràpid](#quick-start)** • **[Instal·lació](#install)** • **[CLI](#command-line)** • **[Biblioteca](#library)** • **[Directament a la GPU](#direct-to-gpu)** • **[Benchmarks](#benchmarks)** • **[Contribució](#contributing)** • **[Llicència](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • **Català** • [Türkçe](README.tr.md)

[Tots els idiomes](../languages.md)

</div>

<a id="introduction"></a>
## Introducció

Els fitxers de pesos de model són grans, i una màquina que conserva diversos punts de control
(checkpoints), variants afinades (fine-tuned) i quantitzades gasta la major part del disc en
bytes que es repeteixen o que porten poca informació. COW (Compressed Open Weights) és una
biblioteca de Rust i una eina de línia d'ordres, `cowctl`, que desa aquests fitxers en un
magatzem compacte adreçat per contingut i els retorna **byte per byte**.

- **Sense pèrdua.** Cada fitxer restaurat del magatzem és idèntic al fitxer que hi va entrar.
  El hash BLAKE3 del fitxer sencer es registra en la ingesta i es comprova en cada
  restauració i en cada flux.
- **Només local.** Un magatzem és un directori de fitxers simples. COW no obre cap connexió
  de xarxa i no descarrega res.
- **Falla tancat (fail closed).** Un blob que falta, un segment corrupte, una suma de
  verificació incorrecta o un hash que no coincideix és un error, mai una substitució
  silenciosa. Una restauració escriu en un fitxer o directori temporal i el reanomena al lloc
  definitiu només després de verificar-lo.
- **No cal cap còpia extreta.** Els mateixos bytes verificats es poden transmetre en flux a un
  consumidor (`cowctl tree-cat` o l'API de streaming de Rust) perquè un motor d'inferència
  pugui carregar els pesos directament a la memòria de la GPU sense escriure primer al disc
  una còpia descomprimida.

<a id="highlights"></a>
## Punts destacats

- Deduplicació exacta de tensors idèntics entre fitxers, checkpoints i models.
- Divisió en plans de bytes segons el dtype i codificació entròpica (rANS) per a BF16, F16,
  F32 i altres dtype multibyte; codificació amb model contextual per a matrius BF16.
- Funciona amb qualsevol fitxer: els fitxers safetensors es divideixen per tensor, la resta
  (GGUF, JSON, tokenitzadors, text) es desa com un sol segment.
- Arbres de directoris sencers, amb enllaços simbòlics i permisos, com ara l'estructura d'una
  memòria cau de Hugging Face.
- Ingesta i restauració en paral·lel amb un pressupost de memòria configurable.
- Flux de treball d'extracció, edició, reempaquetat i alliberament per a còpies de treball.
- API de streaming que verifica cada segment abans d'emetre'n els bytes.
- Un connector de format de càrrega per a vLLM (`--load-format cow`) construït sobre la via de
  streaming.

<a id="quick-start"></a>
## Inici ràpid

```bash
# 1. Compilació
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Ingereix un arbre de directoris (una carpeta de model, una memòria cau de Hugging Face, el que sigui)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Inspecciona què hi ha desat
cowctl "$STORE" tree-ls my-models

# 4. Transmet en flux un fitxer desat i compara'l amb l'original
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Extreu tot l'arbre (cada fitxer es verifica abans de reanomenar-lo al lloc definitiu)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

La ingesta només llegeix l'origen; mai el modifica ni l'elimina. Esborreu vosaltres mateixos
els originals quan estigueu satisfets amb el magatzem, o feu servir `tree-release` sobre una
còpia extreta per tornar-la a eliminar un cop comprovada amb el magatzem.

<a id="install"></a>
## Instal·lació

Requereix una cadena d'eines de Rust estable.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Per utilitzar COW des d'un altre projecte de Rust, afegiu la dependència del crate `cow` a
`crates/cow`.

El connector de vLLM és Python pur:

```bash
pip install ./python
```

Vegeu [Directament a la GPU](../direct-to-gpu.md) per instal·lar el connector sense pip.

<a id="command-line"></a>
## Línia d'ordres

`cowctl <store-dir> <command> <args...>`

| Ordre | Finalitat |
|---|---|
| `tree-ingest <name> <dir>` | desa un arbre de directoris |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | reconstrueix un arbre, opcionalment parcial |
| `tree-cat <name> <relpath>` | transmet un fitxer desat a stdout |
| `tree-ls <name>` | llista fitxers i enllaços simbòlics |
| `tree-has <name>` | surt amb 0 quan l'arbre és desat, 4 en cas contrari |
| `tree-status <dest>` | estat d'un arbre extret: clean / modified / repacked |
| `tree-repack <dest>` | desa les edicions fetes en un arbre extret |
| `tree-release <dest>` | elimina un arbre extret que està desat amb seguretat |
| `file-ingest <name> <path>` | desa un sol fitxer |
| `file-extract <name> <dest-dir>` | restaura un sol fitxer |

Codis de sortida: 0 èxit, 1 error, 3 rebutjat, 4 no desat. Referència completa:
[docs/cli.md](../cli.md).

<a id="library"></a>
## Biblioteca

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

El crate també exposa la ingesta, extracció, reempaquetat i alliberament d'un sol fitxer, els
equivalents per a arbres sencers, el streaming verificat (`stream_tree_file`,
`stream_safetensors`) i el descobriment només amb la capçalera (`safetensors_header`). Vegeu
[docs/library.md](../library.md).

<a id="direct-to-gpu"></a>
## Directament a la GPU

Un motor d'inferència normalment llegeix els fitxers de pesos del disc, cosa que vol dir que
el magatzem comprimit s'ha de desempaquetar primer en una segona còpia completa. COW pot, en
canvi, transmetre en flux els bytes verificats de cada fitxer en l'ordre del fitxer, un tensor
cada vegada, a allò que els puja al dispositiu. No s'extreu res, el disc no s'utilitza dues
vegades i l'arrencada en fred no espera cap pas de desempaquetat.

El repositori inclou un connector de vLLM que ho fa:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

La recepta pas a pas, la recepta de Rust per a altres motors i una taula de resolució de
problemes són a [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>
## Com funciona

1. **Segmentació.** Un fitxer safetensors es divideix en la capçalera, cada tensor i els
   possibles bytes de farciment o finals. Els tensors més grans de 16 MiB es tallen en
   fragments als límits de fila. Un fitxer que no és safetensors és un sol segment sense tipus.
2. **Deduplicació exacta.** Cada segment es calcula amb BLAKE3. Un segment que ja és al
   magatzem (mateixos bytes, mateix dtype) no s'escriu de nou, ni entre fitxers ni entre
   arbres.
3. **Divisió en plans.** Els dtype multibyte es divideixen en plans de bytes perquè els camps
   de baixa entropia (exponents de BF16 i F32) quedin separats dels bits sorollosos de la
   mantissa.
4. **Codificació entròpica.** Els plans es codifiquen amb un codificador rANS de quatre
   carrils de taula estàtica o es conserven com a bytes desats. Les matrius BF16 fan servir un
   model contextual: el pla de l'exponent es codifica per interval d'escala de fila i el pla
   del signe i la mantissa per valor d'exponent.
5. **Verificació.** Els blobs porten una suma de verificació, els manifestos porten una suma
   de verificació, cada segment descodificat es compara amb el seu hash registrat i cada
   fitxer restaurat o transmès en flux es compara amb el seu hash BLAKE3 de fitxer sencer.
   Detalls: [docs/format.md](../format.md).

<a id="benchmarks"></a>
## Benchmarks

L'estalvi depèn del contingut. Resultats típics sense pèrdua per dtype: els pesos BF16
estalvien al voltant d'un 34%, FP8 (E4M3) al voltant d'un 17-18%, els checkpoints F32 al
voltant d'un 19%, els fitxers FP4 empaquetats i els quantitzats amb GGUF al voltant d'un 3-5%,
i els tensors compartits entre checkpoints es desen una sola vegada. Una col·lecció mixta de
diversos centenars de GB en què molts models comparteixen tensors va estalviar al voltant d'un
29% en conjunt. Mètode, advertiments i ordres de reproducció:
[docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>
## Model de seguretat

- Els orígens s'obren només en lectura durant la ingesta.
- Cada escriptura al magatzem o a una destinació passa per un fitxer temporal que se sincronitza
  (fsync) i es reanomena al lloc definitiu; si falla, no queda res.
- L'extracció es nega a escriure en una destinació que no estigui buida.
- L'alliberament i el reempaquetat es neguen a actuar quan no poden demostrar que el magatzem
  conté els bytes en qüestió, i indiquen quin fitxer els ha aturat.
- Es validen les rutes de l'arbre i els destins dels enllaços simbòlics; els enllaços han de
  ser relatius i romandre dins de l'arbre, i es rebutgen els nodes de dispositiu, els sockets i
  els fifos.
- Els fluxos només són vàlids si la crida retorna èxit. Un consumidor ha de descartar tot el
  que ha rebut quan el flux informa d'un error.
- No hi ha accés a la xarxa ni cap descàrrega automàtica de res.

<a id="documentation"></a>
## Documentació

| Document | Contingut |
|---|---|
| [docs/format.md](../format.md) | disposició del magatzem, manifestos, registres d'arbre, versionat |
| [docs/cli.md](../cli.md) | referència de `cowctl` |
| [docs/library.md](../library.md) | API de Rust |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | construcció d'engegades directes a la GPU |
| [docs/benchmarks.md](../benchmarks.md) | resultats i reproducció |
| [docs/languages.md](../languages.md) | traduccions |

<a id="contributing"></a>
## Contribució

Els issues i els pull requests són benvinguts. Manteniu els canvis petits i enfocats, afegiu
proves que només utilitzin dades sintètiques i assegureu-vos que `cargo fmt`, `cargo clippy` i
el conjunt de proves passen. No inclogueu pesos de model reals ni dades privades en proves,
issues o pull requests.

<a id="license"></a>
## Llicència

Doble llicència: AGPL-3.0-only o una llicència comercial (vegeu
[LICENSE](../../LICENSE) i [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Les llicències comercials s'emeten a través de
Chiron Courseworks (https://chironcourseworks.com).
