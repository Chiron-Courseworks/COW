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

*Compressed Open Weights(압축 오픈 가중치): 모델 가중치를 무손실로 저장하고, 원본 바이트를 그대로 복원하거나 GPU로 곧바로 스트리밍합니다.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[빠른 시작](#quick-start)** • **[설치](#install)** • **[CLI](#command-line)** • **[라이브러리](#library)** • **[GPU로 직접](#direct-to-gpu)** • **[벤치마크](#benchmarks)** • **[기여하기](#contributing)** • **[라이선스](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • **한국어** • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[모든 언어](../languages.md)

</div>

<a id="introduction"></a>

## 소개

모델 가중치 파일은 크기가 크며, 여러 체크포인트와 파인튜닝 버전, 양자화 변형을 보관하는 머신은 디스크 대부분을 반복되거나 정보량이 적은 바이트에 사용합니다. COW(Compressed Open Weights)는 Rust 라이브러리이자 명령줄 도구인 `cowctl`로, 이러한 파일을 콘텐츠 주소 지정 방식의 컴팩트한 저장소에 보관하고 **바이트 단위로 동일하게** 돌려줍니다.

- **무손실.** 저장소에서 복원한 모든 파일은 넣은 파일과 동일합니다. 파일 전체의 BLAKE3 해시는 수집 시점에 기록되며, 모든 복원과 스트림에서 검증됩니다.
- **로컬 전용.** 저장소는 일반 파일로 이루어진 디렉터리입니다. COW는 네트워크 연결을 열지 않으며 아무것도 다운로드하지 않습니다.
- **실패 시 차단(fail closed).** blob 누락, 세그먼트 손상, 체크섬 오류, 해시 불일치는 조용히 대체되지 않고 항상 오류가 됩니다. 복원은 임시 파일이나 디렉터리에 쓰고, 검증이 끝난 뒤에야 제자리로 이름을 바꿉니다.
- **추출된 사본이 필요 없음.** 검증된 동일한 바이트를 소비자(`cowctl tree-cat` 또는 Rust 스트리밍 API)로 스트리밍할 수 있어, 추론 엔진이 압축 해제된 사본을 디스크에 먼저 쓰지 않고도 가중치를 GPU 메모리로 직접 로드할 수 있습니다.

<a id="highlights"></a>

## 주요 특징

- 파일, 체크포인트, 모델에 걸쳐 동일한 텐서를 정확하게 중복 제거합니다.
- BF16, F16, F32 등 멀티바이트 dtype에 대해 dtype을 인식하는 바이트 플레인 분할과 엔트로피 코딩(rANS)을 수행하며, BF16 행렬에는 컨텍스트 모델 코딩을 사용합니다.
- 모든 파일에서 동작합니다. safetensors 파일은 텐서별로 분할되고, 그 외(GGUF, JSON, 토크나이저, 텍스트)는 하나의 세그먼트로 저장됩니다.
- Hugging Face 캐시 레이아웃처럼 심볼릭 링크와 권한을 포함한 디렉터리 트리 전체를 다룹니다.
- 메모리 예산을 설정할 수 있는 병렬 수집 및 복원.
- 작업 사본을 위한 추출, 편집, 재패킹, 해제 워크플로.
- 바이트를 내보내기 전에 모든 세그먼트를 검증하는 스트리밍 API.
- 스트리밍 경로 위에 구축된 vLLM 로드 포맷 플러그인(`--load-format cow`).

<a id="quick-start"></a>

## 빠른 시작

```bash
# 1. 빌드
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. 디렉터리 트리 수집(모델 폴더, Hugging Face 캐시 등 무엇이든 가능)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. 저장된 내용 확인
cowctl "$STORE" tree-ls my-models

# 4. 저장된 파일 하나를 스트리밍하여 원본과 비교
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. 트리 전체 추출(모든 파일은 제자리로 이름이 바뀌기 전에 검증됨)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

수집은 원본을 읽기만 하며 수정하거나 삭제하지 않습니다. 저장소에 만족하면 원본을 직접 삭제하거나, 추출된 사본에 `tree-release`를 사용하여 저장소와 대조한 뒤 해당 사본을 다시 제거하세요.

<a id="install"></a>

## 설치

안정(stable) 버전의 Rust 툴체인이 필요합니다.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

다른 Rust 프로젝트에서 COW를 사용하려면 `crates/cow`의 `cow` 크레이트에 의존하세요.

vLLM 플러그인은 순수 Python입니다.

```bash
pip install ./python
```

pip 없이 플러그인을 설치하는 방법은 [GPU로 직접](../direct-to-gpu.md)을 참고하세요.

<a id="command-line"></a>

## 명령줄

`cowctl <store-dir> <command> <args...>`

| 명령 | 용도 |
|---|---|
| `tree-ingest <name> <dir>` | 디렉터리 트리를 저장 |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | 트리를 재구성(일부만 추출 가능) |
| `tree-cat <name> <relpath>` | 저장된 파일 하나를 stdout으로 스트리밍 |
| `tree-ls <name>` | 파일과 심볼릭 링크 나열 |
| `tree-has <name>` | 트리가 저장되어 있으면 종료 코드 0, 아니면 4 |
| `tree-status <dest>` | 추출된 트리의 상태(clean / modified / repacked) |
| `tree-repack <dest>` | 추출된 트리에 가한 편집을 저장 |
| `tree-release <dest>` | 안전하게 저장된 추출 트리를 삭제 |
| `file-ingest <name> <path>` | 파일 하나를 저장 |
| `file-extract <name> <dest-dir>` | 파일 하나를 복원 |

종료 코드: 0 성공, 1 오류, 3 거부, 4 저장되지 않음. 전체 레퍼런스: [docs/cli.md](../cli.md).

<a id="library"></a>

## 라이브러리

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

이 크레이트는 단일 파일 수집, 추출, 재패킹, 해제와 트리 전체 단위의 대응 기능, 검증된 스트리밍(`stream_tree_file`, `stream_safetensors`), 헤더만 읽는 탐색(`safetensors_header`)도 제공합니다. [docs/library.md](../library.md)를 참고하세요.

<a id="direct-to-gpu"></a>

## GPU로 직접

추론 엔진은 보통 디스크에서 가중치 파일을 읽으므로, 압축된 저장소를 먼저 두 번째 전체 사본으로 풀어야 합니다. 반면 COW는 각 파일의 검증된 바이트를 파일 순서대로 한 번에 텐서 하나씩, 장치로 업로드하는 쪽에 곧바로 스트리밍할 수 있습니다. 아무것도 추출되지 않고, 디스크를 두 번 쓰지 않으며, 콜드 부트가 압축 해제 단계를 기다리지 않습니다.

저장소에는 이를 수행하는 vLLM 플러그인이 포함되어 있습니다.

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

단계별 절차, 다른 엔진을 위한 Rust 사용법, 문제 해결 표는 [docs/direct-to-gpu.md](../direct-to-gpu.md)에 있습니다.

<a id="how-it-works"></a>

## 동작 방식

1. **세그먼트 분할.** safetensors 파일은 헤더, 각 텐서, 그리고 패딩이나 뒤따르는 바이트로 분할됩니다. 16 MiB보다 큰 텐서는 행 경계에서 청크로 잘립니다. safetensors가 아닌 파일은 타입이 없는 하나의 세그먼트가 됩니다.
2. **정확한 중복 제거.** 각 세그먼트는 BLAKE3로 해시됩니다. 이미 저장소에 있는 세그먼트(같은 바이트, 같은 dtype)는 파일 간, 트리 간에도 다시 쓰이지 않습니다.
3. **플레인 분할.** 멀티바이트 dtype은 바이트 플레인으로 분할되어, 엔트로피가 낮은 필드(BF16과 F32의 지수)가 노이즈가 많은 가수 비트와 분리됩니다.
4. **엔트로피 코딩.** 각 플레인은 4레인 정적 테이블 rANS 코더로 코딩되거나 저장된 바이트 그대로 유지됩니다. BF16 행렬은 컨텍스트 모델을 사용하며, 지수 플레인은 행 스케일 구간별로, 부호와 가수 플레인은 지수 값별로 코딩됩니다.
5. **검증.** blob에는 체크섬이 있고 매니페스트에도 체크섬이 있으며, 디코딩된 모든 세그먼트는 기록된 해시와 비교되고, 복원되거나 스트리밍된 모든 파일은 파일 전체의 BLAKE3 해시와 비교됩니다. 자세한 내용: [docs/format.md](../format.md).

<a id="benchmarks"></a>

## 벤치마크

절감량은 내용에 따라 달라집니다. dtype별 대표적인 무손실 결과는 다음과 같습니다. BF16 가중치는 약 34%, FP8(E4M3)은 약 17-18%, F32 체크포인트는 약 19%, 패킹된 FP4와 GGUF 양자화 파일은 약 3-5%를 절감하며, 체크포인트 간에 공유되는 텐서는 한 번만 저장됩니다. 많은 모델이 텐서를 공유하는 수백 GB 규모의 혼합 컬렉션에서는 전체적으로 약 29%를 절감했습니다. 방법, 유의 사항, 재현 명령: [docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>

## 안전 모델

- 수집하는 동안 원본은 읽기 전용으로 열립니다.
- 저장소나 대상에 대한 모든 쓰기는 fsync된 임시 파일을 거쳐 이름 변경으로 제자리에 놓이며, 실패하면 아무것도 남지 않습니다.
- 추출은 비어 있지 않은 대상에 쓰기를 거부합니다.
- 해제와 재패킹은 저장소가 해당 바이트를 보유하고 있음을 증명할 수 없으면 실행을 거부하고, 어떤 파일 때문에 멈췄는지 알려줍니다.
- 트리 경로와 심볼릭 링크 대상은 검증됩니다. 링크는 상대 경로여야 하고 트리 안에 머물러야 하며, 장치 노드, 소켓, fifo는 거부됩니다.
- 스트림은 호출이 성공을 반환한 경우에만 유효합니다. 스트림이 오류를 보고하면 소비자는 받은 모든 것을 폐기해야 합니다.
- 네트워크 접근이 없으며 아무것도 자동으로 다운로드하지 않습니다.

<a id="documentation"></a>

## 문서

| 문서 | 내용 |
|---|---|
| [docs/format.md](../format.md) | 저장소 레이아웃, 매니페스트, 트리 레코드, 버전 관리 |
| [docs/cli.md](../cli.md) | `cowctl` 레퍼런스 |
| [docs/library.md](../library.md) | Rust API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | GPU 직접 실행 구성 |
| [docs/benchmarks.md](../benchmarks.md) | 결과 및 재현 |
| [docs/languages.md](../languages.md) | 번역 |

<a id="contributing"></a>

## 기여하기

이슈와 풀 리퀘스트를 환영합니다. 변경은 작고 집중적으로 유지하고, 합성 데이터만 사용하는 테스트를 추가하며, `cargo fmt`, `cargo clippy`, 테스트 스위트가 통과하는지 확인하세요. 테스트, 이슈, 풀 리퀘스트에 실제 모델 가중치나 비공개 데이터를 포함하지 마세요.

<a id="license"></a>

## 라이선스

AGPL-3.0-only 또는 상업용 라이선스의 이중 라이선스입니다([LICENSE](../../LICENSE) 및 [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md) 참조). Copyright 2026 Matthew D. Murphy. 상업용 라이선스는 Chiron Courseworks (https://chironcourseworks.com)를 통해 발급됩니다.
