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

*Compressed Open Weights (pesos abiertos comprimidos): almacena los pesos de los modelos sin pérdida, restaura los bytes exactos o transmítelos directamente a la GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Inicio rápido](#quick-start)** • **[Instalación](#install)** • **[CLI](#command-line)** • **[Biblioteca](#library)** • **[Directo a la GPU](#direct-to-gpu)** • **[Benchmarks](#benchmarks)** • **[Contribuir](#contributing)** • **[Licencia](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • **Español (Latinoamérica)** • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Todos los idiomas](../languages.md)

</div>

<a id="introduction"></a>

## Introducción

Los archivos de pesos de modelos son grandes, y una máquina que guarda varios checkpoints, ajustes finos y variantes cuantizadas usa la mayor parte de su disco en bytes que se repiten o que aportan poca información. COW (Compressed Open Weights) es una biblioteca de Rust y una herramienta de línea de comandos, `cowctl`, que guarda esos archivos en un almacén compacto direccionado por contenido y los devuelve **byte por byte**.

- **Sin pérdida.** Cada archivo restaurado desde el almacén es idéntico al archivo que se ingresó. El hash BLAKE3 del archivo completo se registra al ingresarlo y se verifica en cada restauración y en cada flujo.
- **Solo local.** Un almacén es un directorio de archivos normales. COW no abre conexiones de red ni descarga nada.
- **Falla cerrando.** Un blob faltante, un segmento corrupto, una suma de verificación incorrecta o un hash que no coincide son un error, nunca una sustitución silenciosa. Una restauración escribe en un archivo o directorio temporal y lo renombra a su destino solo después de la verificación.
- **No se necesita una copia extraída.** Los mismos bytes verificados pueden transmitirse a un consumidor (`cowctl tree-cat`, o la API de streaming de Rust) para que un motor de inferencia cargue los pesos directamente en la memoria de la GPU sin escribir antes una copia descomprimida en el disco.

<a id="highlights"></a>

## Características principales

- Deduplicación exacta de tensores idénticos entre archivos, checkpoints y modelos.
- División en planos de bytes según el dtype y codificación entrópica (rANS) para BF16, F16, F32 y otros dtypes multibyte; codificación con modelado de contexto para matrices BF16.
- Funciona con cualquier archivo: los archivos safetensors se dividen por tensor y todo lo demás (GGUF, JSON, tokenizadores, texto) se almacena como un único segmento.
- Árboles de directorios completos, con enlaces simbólicos y permisos, como la estructura de caché de Hugging Face.
- Ingreso y restauración en paralelo con un presupuesto de memoria configurable.
- Flujo de trabajo de extracción, edición, reempaquetado y liberación para copias de trabajo.
- API de streaming que verifica cada segmento antes de emitir sus bytes.
- Un plugin de formato de carga para vLLM (`--load-format cow`) construido sobre la ruta de streaming.

<a id="quick-start"></a>

## Inicio rápido

```bash
# 1. Compilar
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Ingresar un árbol de directorios (una carpeta de modelo, una caché de Hugging Face, lo que sea)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Revisar lo que está almacenado
cowctl "$STORE" tree-ls my-models

# 4. Transmitir un archivo almacenado y compararlo con el original
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Extraer el árbol completo (cada archivo se verifica antes del renombrado a su destino)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

El ingreso solo lee el origen; nunca lo modifica ni lo elimina. Borra los originales tú mismo cuando estés conforme con el almacén, o usa `tree-release` sobre una copia extraída para eliminarla de nuevo después de verificarla contra el almacén.

<a id="install"></a>

## Instalación

Requiere una cadena de herramientas de Rust estable.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Para usar COW desde otro proyecto de Rust, depende del crate `cow` en `crates/cow`.

El plugin de vLLM es Python puro:

```bash
pip install ./python
```

Consulta [Directo a la GPU](../direct-to-gpu.md) para instalar el plugin sin pip.

<a id="command-line"></a>

## Línea de comandos

`cowctl <store-dir> <command> <args...>`

| Comando | Propósito |
|---|---|
| `tree-ingest <name> <dir>` | almacena un árbol de directorios |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | reconstruye un árbol, opcionalmente de forma parcial |
| `tree-cat <name> <relpath>` | transmite un archivo almacenado a stdout |
| `tree-ls <name>` | lista archivos y enlaces simbólicos |
| `tree-has <name>` | termina con 0 cuando el árbol está almacenado, con 4 en caso contrario |
| `tree-status <dest>` | estado clean / modified / repacked de un árbol extraído |
| `tree-repack <dest>` | almacena las ediciones hechas en un árbol extraído |
| `tree-release <dest>` | elimina un árbol extraído que está almacenado de forma segura |
| `file-ingest <name> <path>` | almacena un archivo |
| `file-extract <name> <dest-dir>` | restaura un archivo |

Códigos de salida: 0 éxito, 1 error, 3 rechazado, 4 no almacenado. Referencia completa: [docs/cli.md](../cli.md).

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

El crate también expone el ingreso, la extracción, el reempaquetado y la liberación de archivos individuales, los equivalentes para árboles completos, el streaming verificado (`stream_tree_file`, `stream_safetensors`) y el descubrimiento solo de encabezados (`safetensors_header`). Consulta [docs/library.md](../library.md).

<a id="direct-to-gpu"></a>

## Directo a la GPU

Un motor de inferencia normalmente lee los archivos de pesos desde el disco, lo que obliga a desempaquetar primero el almacén comprimido en una segunda copia completa. COW puede, en cambio, transmitir los bytes verificados de cada archivo en el orden del archivo, un tensor a la vez, a lo que sea que los suba al dispositivo. No se extrae nada, el disco no se usa dos veces y el arranque en frío no espera ningún paso de desempaquetado.

El repositorio incluye un plugin de vLLM que hace esto:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

La receta paso a paso, la receta en Rust para otros motores y una tabla de solución de problemas están en [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>

## Cómo funciona

1. **Segmentación.** Un archivo safetensors se divide en su encabezado, cada tensor y cualquier relleno o byte final. Los tensores de más de 16 MiB se cortan en fragmentos en los límites de fila. Un archivo que no es safetensors es un único segmento sin tipo.
2. **Deduplicación exacta.** Cada segmento se calcula con hash BLAKE3. Un segmento que ya está en el almacén (mismos bytes, mismo dtype) no se vuelve a escribir, ni entre archivos ni entre árboles.
3. **División en planos.** Los dtypes multibyte se dividen en planos de bytes para separar los campos de baja entropía (los exponentes de BF16 y F32) de los bits ruidosos de la mantisa.
4. **Codificación entrópica.** Los planos se codifican con un codificador rANS de tabla estática de cuatro carriles o se conservan como bytes almacenados. Las matrices BF16 usan un modelo de contexto: el plano de exponentes se codifica por intervalo de escala de fila, y el plano de signo y mantisa, por valor de exponente.
5. **Verificación.** Los blobs llevan una suma de verificación, los manifiestos llevan una suma de verificación, cada segmento decodificado se compara con su hash registrado y cada archivo restaurado o transmitido se compara con su hash BLAKE3 del archivo completo. Detalles: [docs/format.md](../format.md).

<a id="benchmarks"></a>

## Benchmarks

El ahorro depende del contenido. Resultados típicos sin pérdida por dtype: los pesos BF16 ahorran alrededor del 34 %, FP8 (E4M3) alrededor del 17-18 %, los checkpoints F32 alrededor del 19 %, y los archivos FP4 empaquetados y cuantizados en GGUF alrededor del 3-5 %; los tensores compartidos entre checkpoints se almacenan una sola vez. Una colección mixta de varios cientos de GB en la que muchos modelos comparten tensores ahorró alrededor del 29 % en total. Método, salvedades y comandos de reproducción: [docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>

## Modelo de seguridad

- Los orígenes se abren en modo de solo lectura durante el ingreso.
- Toda escritura en el almacén o en un destino pasa por un archivo temporal al que se le aplica fsync y que se renombra a su destino; si algo falla, no queda nada atrás.
- La extracción se niega a escribir en un destino que no esté vacío.
- La liberación y el reempaquetado se niegan a actuar cuando no pueden demostrar que el almacén contiene los bytes en cuestión, e indican qué archivo los detuvo.
- Las rutas del árbol y los destinos de los enlaces simbólicos se validan; los enlaces deben ser relativos y quedarse dentro del árbol, y se rechazan los nodos de dispositivo, los sockets y las fifos.
- Los flujos solo son válidos si la llamada devuelve éxito. Un consumidor debe descartar todo lo que recibió cuando el flujo reporta un error.
- No hay acceso a la red ni descarga automática de nada.

<a id="documentation"></a>

## Documentación

| Documento | Contenido |
|---|---|
| [docs/format.md](../format.md) | estructura del almacén, manifiestos, registros de árbol, versionado |
| [docs/cli.md](../cli.md) | referencia de `cowctl` |
| [docs/library.md](../library.md) | API de Rust |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | cómo armar lanzamientos directos a la GPU |
| [docs/benchmarks.md](../benchmarks.md) | resultados y reproducción |
| [docs/languages.md](../languages.md) | traducciones |

<a id="contributing"></a>

## Contribuir

Los issues y los pull requests son bienvenidos. Mantén los cambios pequeños y enfocados, agrega pruebas que usen solo datos sintéticos y asegúrate de que `cargo fmt`, `cargo clippy` y la suite de pruebas pasen. No incluyas pesos de modelos reales ni datos privados en pruebas, issues o pull requests.

<a id="license"></a>

## Licencia

Doble licencia: AGPL-3.0-only o una licencia comercial (consulta [LICENSE](../../LICENSE) y [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)). Copyright 2026 Matthew D. Murphy. Las licencias comerciales se emiten a través de Chiron Courseworks (https://chironcourseworks.com).
