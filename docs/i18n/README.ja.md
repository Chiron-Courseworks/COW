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

*Compressed Open Weights(圧縮オープンウェイト): モデルの重みをロスレスで保存し、元のバイト列をそのまま復元するか、GPU へ直接ストリーミングします。*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[クイックスタート](#quick-start)** • **[インストール](#install)** • **[CLI](#command-line)** • **[ライブラリ](#library)** • **[GPU へ直接](#direct-to-gpu)** • **[ベンチマーク](#benchmarks)** • **[コントリビュート](#contributing)** • **[ライセンス](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • **日本語** • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[すべての言語](../languages.md)

</div>

<a id="introduction"></a>

## はじめに

モデルの重みファイルは大きく、複数のチェックポイント、ファインチューニング版、量子化版を保持するマシンでは、ディスクの大部分が重複したバイトや情報量の少ないバイトに費やされます。COW (Compressed Open Weights) は Rust ライブラリとコマンドラインツール `cowctl` で、これらのファイルをコンテンツアドレス方式のコンパクトなストアに保存し、**バイト単位で完全に同一**の状態で返します。

- **ロスレス。** ストアから復元されたすべてのファイルは、投入したファイルと同一です。ファイル全体の BLAKE3 ハッシュは取り込み時に記録され、復元とストリーミングのたびに検証されます。
- **ローカル専用。** ストアは通常のファイルからなるディレクトリです。COW はネットワーク接続を開かず、何もダウンロードしません。
- **フェイルクローズド。** blob の欠落、セグメントの破損、チェックサム不正、ハッシュの不一致は、黙って置き換えられることなく常にエラーになります。復元は一時ファイルまたは一時ディレクトリに書き込み、検証後にはじめてリネームして配置します。
- **展開済みコピーは不要。** 検証済みの同じバイト列をコンシューマー(`cowctl tree-cat` または Rust のストリーミング API)へ流せるため、推論エンジンは展開したコピーを先にディスクへ書き出すことなく、重みを GPU メモリへ直接ロードできます。

<a id="highlights"></a>

## 特長

- ファイル、チェックポイント、モデルをまたいで、同一テンソルを完全に重複排除します。
- BF16、F16、F32 などのマルチバイト dtype に対し、dtype を考慮したバイトプレーン分割とエントロピー符号化(rANS)を行います。BF16 行列にはコンテキストモデル符号化を用います。
- あらゆるファイルに対応します。safetensors ファイルはテンソルごとに分割され、それ以外(GGUF、JSON、トークナイザー、テキスト)は単一セグメントとして保存されます。
- Hugging Face キャッシュのレイアウトなど、シンボリックリンクやパーミッションを含むディレクトリツリー全体を扱えます。
- メモリ予算を設定できる並列の取り込みと復元。
- 作業用コピーのための展開、編集、再パック、解放のワークフロー。
- バイト列を出力する前にすべてのセグメントを検証するストリーミング API。
- ストリーミング経路上に構築された vLLM のロードフォーマットプラグイン(`--load-format cow`)。

<a id="quick-start"></a>

## クイックスタート

```bash
# 1. ビルド
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. ディレクトリツリーを取り込む(モデルフォルダ、Hugging Face キャッシュなど何でも可)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. 保存されている内容を確認する
cowctl "$STORE" tree-ls my-models

# 4. 保存済みファイルを 1 つストリーミングし、元のファイルと比較する
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. ツリー全体を展開する(すべてのファイルは、リネームして配置される前に検証される)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

取り込みはソースを読み取るだけで、変更も削除もしません。ストアに満足したら元のファイルをご自身で削除するか、展開したコピーに対して `tree-release` を使い、ストアとの照合後にそのコピーを削除してください。

<a id="install"></a>

## インストール

安定版の Rust ツールチェーンが必要です。

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

別の Rust プロジェクトから COW を使うには、`crates/cow` の `cow` クレートに依存してください。

vLLM プラグインは純粋な Python です。

```bash
pip install ./python
```

pip を使わずにプラグインをインストールする方法は、[GPU へ直接](../direct-to-gpu.md)を参照してください。

<a id="command-line"></a>

## コマンドライン

`cowctl <store-dir> <command> <args...>`

| コマンド | 目的 |
|---|---|
| `tree-ingest <name> <dir>` | ディレクトリツリーを保存する |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | ツリーを再構築する(部分的な展開も可) |
| `tree-cat <name> <relpath>` | 保存済みファイルを 1 つ stdout へストリーミングする |
| `tree-ls <name>` | ファイルとシンボリックリンクを一覧表示する |
| `tree-has <name>` | ツリーが保存済みなら終了コード 0、そうでなければ 4 |
| `tree-status <dest>` | 展開済みツリーの状態(clean / modified / repacked) |
| `tree-repack <dest>` | 展開済みツリーに加えた編集を保存する |
| `tree-release <dest>` | 安全に保存済みの展開済みツリーを削除する |
| `file-ingest <name> <path>` | 1 つのファイルを保存する |
| `file-extract <name> <dest-dir>` | 1 つのファイルを復元する |

終了コード: 0 成功、1 エラー、3 拒否、4 未保存。詳細なリファレンス: [docs/cli.md](../cli.md)。

<a id="library"></a>

## ライブラリ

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

このクレートは、単一ファイルの取り込み、展開、再パック、解放、それらのツリー全体版、検証付きストリーミング(`stream_tree_file`、`stream_safetensors`)、ヘッダーのみの探索(`safetensors_header`)も提供します。[docs/library.md](../library.md)を参照してください。

<a id="direct-to-gpu"></a>

## GPU へ直接

推論エンジンは通常、重みファイルをディスクから読み込むため、圧縮ストアをまず 2 つ目の完全なコピーへ展開する必要があります。COW なら、各ファイルの検証済みバイト列を、ファイル順に 1 テンソルずつ、デバイスへアップロードする処理へ直接ストリーミングできます。何も展開されず、ディスクを二重に使うこともなく、コールドブートが展開ステップを待つこともありません。

リポジトリには、これを行う vLLM プラグインが含まれています。

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

手順書、他のエンジン向けの Rust レシピ、トラブルシューティング表は [docs/direct-to-gpu.md](../direct-to-gpu.md) にあります。

<a id="how-it-works"></a>

## 仕組み

1. **セグメント化。** safetensors ファイルは、ヘッダー、各テンソル、およびパディングや末尾のバイトに分割されます。16 MiB より大きいテンソルは行境界でチャンクに切られます。safetensors でないファイルは、型なしの単一セグメントになります。
2. **完全な重複排除。** 各セグメントは BLAKE3 でハッシュされます。ストアにすでにあるセグメント(同じバイト列、同じ dtype)は、ファイルをまたいでもツリーをまたいでも再度書き込まれません。
3. **プレーン分割。** マルチバイト dtype はバイトプレーンに分割され、低エントロピーのフィールド(BF16 と F32 の指数部)がノイズの多い仮数ビットから分離されます。
4. **エントロピー符号化。** 各プレーンは 4 レーンの静的テーブル rANS コーダーで符号化されるか、保存バイトのまま保持されます。BF16 行列ではコンテキストモデルを使い、指数プレーンは行スケールのビンごとに、符号と仮数のプレーンは指数値ごとに符号化します。
5. **検証。** blob にはチェックサムがあり、マニフェストにもチェックサムがあります。復号されたすべてのセグメントは記録されたハッシュと比較され、復元またはストリーミングされたすべてのファイルはファイル全体の BLAKE3 ハッシュと比較されます。詳細: [docs/format.md](../format.md)。

<a id="benchmarks"></a>

## ベンチマーク

削減量は内容によって変わります。dtype ごとの代表的なロスレス結果は次のとおりです。BF16 の重みで約 34%、FP8 (E4M3) で約 17-18%、F32 チェックポイントで約 19%、パックされた FP4 と GGUF 量子化ファイルで約 3-5% を削減でき、チェックポイント間で共有されるテンソルは 1 回だけ保存されます。多くのモデルがテンソルを共有する数百 GB の混合コレクションでは、全体で約 29% を削減しました。手法、注意点、再現コマンド: [docs/benchmarks.md](../benchmarks.md)。

<a id="safety-model"></a>

## 安全性モデル

- 取り込み中、ソースは読み取り専用で開かれます。
- ストアや出力先への書き込みはすべて、fsync した一時ファイルを経由してからリネームで配置されます。失敗時には何も残りません。
- 展開は、空でない出力先への書き込みを拒否します。
- 解放と再パックは、ストアが対象のバイト列を保持していることを証明できない場合は実行を拒否し、どのファイルで停止したかを示します。
- ツリーのパスとシンボリックリンクのターゲットは検証されます。リンクは相対パスでツリー内に収まる必要があり、デバイスノード、ソケット、fifo は拒否されます。
- ストリームは、呼び出しが成功を返した場合にのみ有効です。ストリームがエラーを報告したら、コンシューマーは受け取ったものをすべて破棄しなければなりません。
- ネットワークアクセスはなく、何も自動ダウンロードしません。

<a id="documentation"></a>

## ドキュメント

| ドキュメント | 内容 |
|---|---|
| [docs/format.md](../format.md) | ストアのレイアウト、マニフェスト、ツリーレコード、バージョニング |
| [docs/cli.md](../cli.md) | `cowctl` リファレンス |
| [docs/library.md](../library.md) | Rust API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | GPU 直接起動の構築 |
| [docs/benchmarks.md](../benchmarks.md) | 結果と再現方法 |
| [docs/languages.md](../languages.md) | 翻訳 |

<a id="contributing"></a>

## コントリビュート

Issue とプルリクエストを歓迎します。変更は小さく焦点を絞り、合成データのみを使ったテストを追加し、`cargo fmt`、`cargo clippy`、テストスイートが通ることを確認してください。テスト、Issue、プルリクエストに、実際のモデルの重みや非公開データを含めないでください。

<a id="license"></a>

## ライセンス

AGPL-3.0-only または商用ライセンスのデュアルライセンスです([LICENSE](../../LICENSE) と [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md) を参照)。Copyright 2026 Matthew D. Murphy。商用ライセンスは Chiron Courseworks (https://chironcourseworks.com) を通じて発行されます。
