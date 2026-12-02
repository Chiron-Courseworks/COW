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

*Compressed Open Weights : stockez les poids de modèles sans perte, restaurez les octets exacts ou diffusez-les directement vers le GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Démarrage rapide](#quick-start)** • **[Installation](#install)** • **[CLI](#command-line)** • **[Bibliothèque](#library)** • **[Direct vers le GPU](#direct-to-gpu)** • **[Benchmarks](#benchmarks)** • **[Contribuer](#contributing)** • **[Licence](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • **Français** • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Toutes les langues](../languages.md)

</div>

<a id="introduction"></a>

## Introduction

Les fichiers de poids de modèles sont volumineux, et une machine qui conserve plusieurs checkpoints,
fine-tunes et variantes quantifiées consacre l'essentiel de son disque à des octets qui se répètent
ou qui portent peu d'information. COW (Compressed Open Weights) est une bibliothèque Rust et un
outil en ligne de commande, `cowctl`, qui stocke ces fichiers dans un magasin compact adressé par
contenu et les restitue **octet pour octet**.

- **Sans perte.** Chaque fichier restauré depuis le magasin est identique au fichier d'origine.
  Le hash BLAKE3 du fichier entier est enregistré à l'ingestion et vérifié à chaque restauration
  et à chaque flux.
- **Local uniquement.** Un magasin est un répertoire de fichiers ordinaires. COW n'ouvre aucune
  connexion réseau et ne télécharge rien.
- **Échec fermé.** Un blob manquant, un segment corrompu, une somme de contrôle erronée ou une
  discordance de hash est une erreur, jamais une substitution silencieuse. Une restauration écrit
  dans un fichier ou un répertoire temporaire et ne le renomme à sa place qu'après vérification.
- **Aucune copie extraite requise.** Les mêmes octets vérifiés peuvent être diffusés vers un
  consommateur (`cowctl tree-cat`, ou l'API de streaming Rust) afin qu'un moteur d'inférence charge
  les poids directement en mémoire GPU sans écrire d'abord une copie décompressée sur le disque.

<a id="highlights"></a>

## Points forts

- Déduplication exacte des tenseurs identiques entre fichiers, checkpoints et modèles.
- Séparation en plans d'octets et codage entropique (rANS) tenant compte du dtype pour BF16, F16,
  F32 et les autres dtypes multi-octets ; codage à modélisation de contexte pour les matrices BF16.
- Fonctionne sur n'importe quel fichier : les fichiers safetensors sont découpés par tenseur, tout
  le reste (GGUF, JSON, tokenizers, texte) est stocké comme un segment unique.
- Arborescences de répertoires complètes, liens symboliques et permissions compris, comme la
  structure d'un cache Hugging Face.
- Ingestion et restauration parallèles avec un budget mémoire configurable.
- Flux d'extraction, d'édition, de reconditionnement et de libération pour les copies de travail.
- API de streaming qui vérifie chaque segment avant l'émission de ses octets.
- Un plugin de format de chargement vLLM (`--load-format cow`) construit sur le chemin de streaming.

<a id="quick-start"></a>

## Démarrage rapide

```bash
# 1. Compiler
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Ingérer une arborescence (un dossier de modèles, un cache Hugging Face, n'importe quoi)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Inspecter ce qui est stocké
cowctl "$STORE" tree-ls my-models

# 4. Diffuser un fichier stocké et le comparer à l'original
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Extraire toute l'arborescence (chaque fichier est vérifié avant d'être renommé à sa place)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

L'ingestion ne fait que lire la source ; elle ne la modifie ni ne la supprime jamais. Supprimez
vous-même les originaux une fois satisfait du magasin, ou utilisez `tree-release` sur une copie
extraite pour la supprimer à nouveau après vérification par rapport au magasin.

<a id="install"></a>

## Installation

Nécessite une toolchain Rust stable.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Pour utiliser COW depuis un autre projet Rust, dépendez du crate `cow` dans `crates/cow`.

Le plugin vLLM est du Python pur :

```bash
pip install ./python
```

Voir [Direct vers le GPU](../direct-to-gpu.md) pour installer le plugin sans pip.

<a id="command-line"></a>

## Ligne de commande

`cowctl <store-dir> <command> <args...>`

| Commande | Rôle |
|---|---|
| `tree-ingest <name> <dir>` | stocke une arborescence de répertoires |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | reconstruit une arborescence, éventuellement partielle |
| `tree-cat <name> <relpath>` | diffuse un fichier stocké vers la sortie standard |
| `tree-ls <name>` | liste les fichiers et les liens symboliques |
| `tree-has <name>` | code de sortie 0 si l'arborescence est stockée, 4 sinon |
| `tree-status <dest>` | état clean / modified / repacked d'une arborescence extraite |
| `tree-repack <dest>` | stocke les modifications apportées à une arborescence extraite |
| `tree-release <dest>` | supprime une arborescence extraite qui est stockée en toute sécurité |
| `file-ingest <name> <path>` | stocke un seul fichier |
| `file-extract <name> <dest-dir>` | restaure un seul fichier |

Codes de sortie : 0 succès, 1 erreur, 3 refusé, 4 non stocké. Référence complète :
[docs/cli.md](../cli.md).

<a id="library"></a>

## Bibliothèque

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

Le crate expose aussi l'ingestion, l'extraction, le reconditionnement et la libération de fichiers
individuels, les équivalents pour des arborescences entières, le streaming vérifié
(`stream_tree_file`, `stream_safetensors`) et la découverte par en-tête seul
(`safetensors_header`). Voir [docs/library.md](../library.md).

<a id="direct-to-gpu"></a>

## Direct vers le GPU

Un moteur d'inférence lit normalement les fichiers de poids depuis le disque, ce qui oblige à
décompresser d'abord le magasin compressé en une seconde copie complète. COW peut à la place
diffuser les octets vérifiés de chaque fichier, dans l'ordre du fichier, un tenseur à la fois,
vers ce qui les téléverse sur le périphérique. Rien n'est extrait, le disque n'est pas utilisé
deux fois et le démarrage à froid n'attend aucune étape de décompression.

Le dépôt fournit un plugin vLLM qui fait cela :

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

La marche à suivre pas à pas, la recette Rust pour d'autres moteurs et un tableau de dépannage
se trouvent dans [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>

## Fonctionnement

1. **Segmentation.** Un fichier safetensors est découpé en son en-tête, chaque tenseur, et les
   éventuels octets de remplissage ou de fin. Les tenseurs de plus de 16 MiB sont coupés en blocs
   sur des frontières de lignes. Un fichier qui n'est pas safetensors constitue un unique segment
   non typé.
2. **Déduplication exacte.** Chaque segment est haché avec BLAKE3. Un segment déjà présent dans le
   magasin (mêmes octets, même dtype) n'est pas réécrit, d'un fichier à l'autre et d'une
   arborescence à l'autre.
3. **Séparation en plans.** Les dtypes multi-octets sont séparés en plans d'octets afin que les
   champs de faible entropie (exposants BF16 et F32) soient isolés des bits de mantisse bruités.
4. **Codage entropique.** Les plans sont codés avec un codeur rANS à table statique à quatre voies
   ou conservés tels quels. Les matrices BF16 utilisent un modèle de contexte : le plan des
   exposants est codé par intervalle d'échelle de ligne, et le plan du signe et de la mantisse par
   valeur d'exposant.
5. **Vérification.** Les blobs portent une somme de contrôle, les manifestes portent une somme de
   contrôle, chaque segment décodé est comparé à son hash enregistré et chaque fichier restauré ou
   diffusé est comparé à son hash BLAKE3 de fichier entier. Détails : [docs/format.md](../format.md).

<a id="benchmarks"></a>

## Benchmarks

Les économies dépendent du contenu. Résultats sans perte typiques par dtype : les poids BF16
économisent environ 34 %, FP8 (E4M3) environ 17-18 %, les checkpoints F32 environ 19 %, les
fichiers FP4 empaquetés et quantifiés GGUF environ 3-5 %, et les tenseurs partagés entre
checkpoints ne sont stockés qu'une fois. Une collection hétérogène de plusieurs centaines de Go
dans laquelle de nombreux modèles partagent des tenseurs a économisé environ 29 % au total.
Méthode, réserves et commandes de reproduction : [docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>

## Modèle de sûreté

- Les sources sont ouvertes en lecture seule pendant l'ingestion.
- Toute écriture dans le magasin ou vers une destination passe par un fichier temporaire
  synchronisé par fsync puis renommé à sa place ; en cas d'échec, rien ne subsiste.
- L'extraction refuse d'écrire dans une destination non vide.
- La libération et le reconditionnement refusent d'agir lorsqu'ils ne peuvent pas prouver que le
  magasin contient les octets concernés, et indiquent quel fichier les a arrêtés.
- Les chemins d'arborescence et les cibles de liens symboliques sont validés ; les liens doivent
  être relatifs et rester dans l'arborescence, et les fichiers de périphérique, sockets et fifos
  sont rejetés.
- Les flux ne sont valides que si l'appel renvoie un succès. Un consommateur doit écarter tout ce
  qu'il a reçu lorsque le flux signale une erreur.
- Il n'y a aucun accès réseau ni téléchargement automatique de quoi que ce soit.

<a id="documentation"></a>

## Documentation

| Document | Contenu |
|---|---|
| [docs/format.md](../format.md) | structure du magasin, manifestes, enregistrements d'arborescence, versionnement |
| [docs/cli.md](../cli.md) | référence de `cowctl` |
| [docs/library.md](../library.md) | API Rust |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | construire des lancements direct vers le GPU |
| [docs/benchmarks.md](../benchmarks.md) | résultats et reproduction |
| [docs/languages.md](../languages.md) | traductions |

<a id="contributing"></a>

## Contribuer

Les issues et les pull requests sont les bienvenues. Gardez des changements petits et ciblés,
ajoutez des tests n'utilisant que des données synthétiques, et assurez-vous que `cargo fmt`,
`cargo clippy` et la suite de tests passent. N'incluez ni poids de modèles réels ni données
privées dans les tests, les issues ou les pull requests.

<a id="license"></a>

## Licence

Double licence : AGPL-3.0-only ou licence commerciale (voir
[LICENSE](../../LICENSE) et [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Les licences commerciales sont délivrées par
Chiron Courseworks (https://chironcourseworks.com).
