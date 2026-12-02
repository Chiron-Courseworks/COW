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

*Compressed Open Weights（压缩开放权重）：无损存储模型权重，还原出完全一致的字节，或将其直接流式传输到 GPU。*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[快速开始](#quick-start)** • **[安装](#install)** • **[命令行](#command-line)** • **[库](#library)** • **[直达 GPU](#direct-to-gpu)** • **[基准测试](#benchmarks)** • **[参与贡献](#contributing)** • **[许可证](#license)**

[English](../../README.md) • **简体中文** • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[所有语言](../languages.md)

</div>

<a id="introduction"></a>

## 简介

模型权重文件体积庞大，一台同时保存多个检查点、微调版本和量化变体的机器，其大部分磁盘空间都消耗在重复或信息量很低的字节上。COW（Compressed Open Weights）是一个 Rust 库，同时提供命令行工具 `cowctl`，它把这些文件存入紧凑的内容寻址存储，并**逐字节**原样还原。

- **无损。** 从存储中还原的每个文件都与写入时的文件完全相同。整文件的 BLAKE3 哈希在导入时记录，并在每次还原和每次流式传输时校验。
- **仅限本地。** 存储就是一个由普通文件组成的目录。COW 不建立任何网络连接，也不下载任何内容。
- **失败即关闭。** 缺失的 blob、损坏的段、错误的校验和或哈希不匹配都会报错，绝不会被悄悄替换。还原时先写入临时文件或目录，校验通过后才重命名到位。
- **无需解压副本。** 同样经过校验的字节可以流式传输给使用方（`cowctl tree-cat` 或 Rust 流式 API），使推理引擎无需先把解压副本写入磁盘，就能把权重直接加载到 GPU 显存。

<a id="highlights"></a>

## 特性

- 对跨文件、跨检查点、跨模型的相同张量进行精确去重。
- 针对 BF16、F16、F32 及其他多字节数据类型，按 dtype 拆分字节平面并进行熵编码（rANS）；对 BF16 矩阵采用上下文建模编码。
- 适用于任何文件：safetensors 文件按张量拆分，其余文件（GGUF、JSON、分词器、文本）作为单个段存储。
- 支持整个目录树，包括符号链接和权限，例如 Hugging Face 缓存布局。
- 并行导入与还原，内存预算可配置。
- 面向工作副本的提取、编辑、重新打包和释放工作流。
- 流式 API 会在输出字节之前校验每个段。
- 基于流式路径构建的 vLLM 加载格式插件（`--load-format cow`）。

<a id="quick-start"></a>

## 快速开始

```bash
# 1. 构建
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. 导入一个目录树（模型文件夹、Hugging Face 缓存，任意目录均可）
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. 查看已存储的内容
cowctl "$STORE" tree-ls my-models

# 4. 流式输出一个已存储的文件，并与原文件比较
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. 提取整个目录树（每个文件在重命名到位之前都会经过校验）
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

导入只读取源文件，绝不修改或删除它。确认存储无误后，请自行删除原始文件；也可以对已提取的副本使用 `tree-release`，在与存储核对通过后将其移除。

<a id="install"></a>

## 安装

需要稳定版 Rust 工具链。

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

若要在其他 Rust 项目中使用 COW，请依赖 `crates/cow` 中的 `cow` crate。

vLLM 插件是纯 Python 实现：

```bash
pip install ./python
```

不使用 pip 安装插件的方法，请参阅[直达 GPU](../direct-to-gpu.md)。

<a id="command-line"></a>

## 命令行

`cowctl <store-dir> <command> <args...>`

| 命令 | 用途 |
|---|---|
| `tree-ingest <name> <dir>` | 存储一个目录树 |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | 重建目录树，可只提取一部分 |
| `tree-cat <name> <relpath>` | 将一个已存储的文件流式输出到 stdout |
| `tree-ls <name>` | 列出文件和符号链接 |
| `tree-has <name>` | 目录树已存储时退出码为 0，否则为 4 |
| `tree-status <dest>` | 已提取目录树的状态：clean / modified / repacked |
| `tree-repack <dest>` | 存储对已提取目录树所做的编辑 |
| `tree-release <dest>` | 删除已安全存储的已提取目录树 |
| `file-ingest <name> <path>` | 存储单个文件 |
| `file-extract <name> <dest-dir>` | 还原单个文件 |

退出码：0 成功，1 错误，3 拒绝，4 未存储。完整参考：[docs/cli.md](../cli.md)。

<a id="library"></a>

## 库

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

该 crate 还提供单文件的导入、提取、重新打包和释放，对应的整树操作，经过校验的流式传输（`stream_tree_file`、`stream_safetensors`），以及仅读取头部的发现功能（`safetensors_header`）。参见 [docs/library.md](../library.md)。

<a id="direct-to-gpu"></a>

## 直达 GPU

推理引擎通常从磁盘读取权重文件，这意味着必须先把压缩存储解包成第二份完整副本。COW 则可以按文件顺序、一次一个张量地，把每个文件经过校验的字节流式传输给负责上传到设备的组件。无需提取，磁盘不会被重复占用，冷启动也不必等待解包步骤。

本仓库提供了实现这一功能的 vLLM 插件：

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

分步指南、面向其他引擎的 Rust 用法以及故障排查表见 [docs/direct-to-gpu.md](../direct-to-gpu.md)。

<a id="how-it-works"></a>

## 工作原理

1. **分段。** safetensors 文件被拆分为头部、每个张量，以及任何填充或尾部字节。大于 16 MiB 的张量按行边界切成块。非 safetensors 文件作为一个无类型的段。
2. **精确去重。** 每个段用 BLAKE3 计算哈希。存储中已有的段（字节相同、dtype 相同）不会再次写入，跨文件、跨目录树均如此。
3. **平面拆分。** 多字节数据类型被拆分为字节平面，使低熵字段（BF16 和 F32 的指数）与噪声较大的尾数位分开。
4. **熵编码。** 各平面使用四通道静态表 rANS 编码器编码，或按原样字节保存。BF16 矩阵使用上下文模型：指数平面按每行缩放分箱编码，符号与尾数平面按指数值编码。
5. **校验。** blob 带有校验和，清单带有校验和，每个解码出的段都与其记录的哈希比对，每个还原或流式传输的文件都与其整文件 BLAKE3 哈希比对。详情：[docs/format.md](../format.md)。

<a id="benchmarks"></a>

## 基准测试

节省的空间取决于内容。按 dtype 划分的典型无损结果：BF16 权重约节省 34%，FP8 (E4M3) 约 17-18%，F32 检查点约 19%，打包的 FP4 和 GGUF 量化文件约 3-5%，检查点之间共享的张量只存储一次。一个数百 GB、其中许多模型共享张量的混合集合，总体约节省 29%。方法、注意事项和复现命令：[docs/benchmarks.md](../benchmarks.md)。

<a id="safety-model"></a>

## 安全模型

- 导入期间以只读方式打开源文件。
- 对存储或目标位置的每次写入都先写入临时文件，经 fsync 后再重命名到位；失败时不会留下任何残留。
- 提取时拒绝写入非空的目标目录。
- 当无法证明存储持有相关字节时，释放和重新打包会拒绝执行，并指明是哪个文件导致其停止。
- 目录树路径和符号链接目标都会被验证；链接必须是相对路径并保持在目录树内，设备节点、套接字和 fifo 会被拒绝。
- 只有调用返回成功，流才有效。当流报告错误时，使用方必须丢弃已收到的全部内容。
- 没有网络访问，也不会自动下载任何内容。

<a id="documentation"></a>

## 文档

| 文档 | 内容 |
|---|---|
| [docs/format.md](../format.md) | 存储布局、清单、目录树记录、版本管理 |
| [docs/cli.md](../cli.md) | `cowctl` 参考 |
| [docs/library.md](../library.md) | Rust API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | 构建直达 GPU 的启动流程 |
| [docs/benchmarks.md](../benchmarks.md) | 结果与复现 |
| [docs/languages.md](../languages.md) | 翻译 |

<a id="contributing"></a>

## 参与贡献

欢迎提交 issue 和 pull request。请保持改动小而聚焦，添加仅使用合成数据的测试，并确保 `cargo fmt`、`cargo clippy` 和测试套件全部通过。请勿在测试、issue 或 pull request 中包含真实的模型权重或私有数据。

<a id="license"></a>

## 许可证

采用 AGPL-3.0-only 或商业许可证双重授权（参见 [LICENSE](../../LICENSE) 和 [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)）。版权所有 2026 Matthew D. Murphy。商业许可证通过 Chiron Courseworks (https://chironcourseworks.com) 颁发。
