# sample-plugin-using-rust

Rust で OBS Studio のネイティブプラグインを開発する検証プロジェクトです。

## 背景と目的

OBS Studio のプラグインは通常 C/C++ で開発します。本プロジェクトでは、Rust の `cdylib` クレートから OBS が要求する C ABI シンボルを直接エクスポートする方式で、Rust によるプラグイン開発の実現可能性を検証します。

具体的な成果物として、過去のブログ記事 (第 1 回) で C 実装した Tint Filter を Rust で移植し、OBS 上で同等に動作することを確認しました。

## 検証環境

| 項目 | バージョン |
|------|-----------|
| OS | Windows 11 Home (Build 26200), x64 |
| OBS Studio | 32.1.0-rc2 (64 bit) |
| OBS SDK | 31.1.1 (obs-plugintemplate 経由で取得) |
| Rust | 1.93.1 (stable) |
| Cargo | 1.93.1 |
| CMake | 4.2.1 |
| MSVC | v143 (Visual Studio 2022 Community) |
| Windows SDK | 10.0.22621.0 |

## ディレクトリ構成

```
.
├── Cargo.toml                  # Rust クレート定義 (cdylib)
├── build.rs                    # ビルドスクリプト (obs.lib のリンク設定)
├── src/
│   ├── lib.rs                  # OBS モジュールエントリポイント
│   ├── ffi.rs                  # OBS SDK に対する FFI 宣言
│   └── tint_filter.rs          # Tint Filter の Rust 実装
├── data/
│   ├── effects/
│   │   └── tint.effect         # 色味乗算シェーダー
│   └── locale/
│       ├── en-US.ini           # 英語ロケール
│       └── ja-JP.ini           # 日本語ロケール
├── sample-plugin-using-rust/   # obs-plugintemplate クローン (OBS SDK 取得用)
│   ├── .deps/                  # CMake が取得した OBS SDK
│   │   ├── include/            # OBS C ヘッダ
│   │   └── lib/                # obs.lib (インポートライブラリ)
│   └── ...
└── target/                     # Cargo ビルド出力
```

## ビルド手順

### 前提条件

OBS SDK のヘッダとインポートライブラリが必要です。`sample-plugin-using-rust/` ディレクトリで obs-plugintemplate の CMake ビルドを一度実行し、`.deps/` 配下に OBS SDK を取得してください。

```bash
cd sample-plugin-using-rust
cmake --preset windows-x64 .
```

### Rust ビルド

プロジェクトルートで以下を実行します。

```bash
cargo build --release
```

`build.rs` が `sample-plugin-using-rust/.deps/lib/` を参照し、`obs.lib` をリンクします。ビルド成功後、`target/release/sample_plugin_using_rust.dll` が生成されます。

### コード品質チェック

```bash
cargo fmt --check
cargo clippy -- -D warnings
```

## インストール手順

OBS のプラグインディレクトリに DLL と data ファイルを配置します。Cargo は DLL 名のハイフンをアンダースコアに変換するため、コピー時にリネームが必要です。

```bash
# DLL のコピーとリネーム
cp target/release/sample_plugin_using_rust.dll \
   "C:/ProgramData/obs-studio/plugins/sample-plugin-using-rust/bin/64bit/sample-plugin-using-rust.dll"

# data ファイルのコピー
cp -r data/effects "C:/ProgramData/obs-studio/plugins/sample-plugin-using-rust/data/"
cp -r data/locale  "C:/ProgramData/obs-studio/plugins/sample-plugin-using-rust/data/"
```

配置後のディレクトリ構成は以下のようになります。

```
C:/ProgramData/obs-studio/plugins/sample-plugin-using-rust/
├── bin/64bit/
│   └── sample-plugin-using-rust.dll
└── data/
    ├── effects/
    │   └── tint.effect
    └── locale/
        ├── en-US.ini
        └── ja-JP.ini
```

## 動作確認

1. OBS を起動します
2. ログに `[sample-plugin-using-rust] plugin loaded successfully` が出力されることを確認します
3. 任意の映像ソースを右クリックし、フィルタを開きます
4. エフェクトフィルタから Tint Filter (Rust) を追加します
5. 色ピッカーで色味を変更し、強度スライダーで効果の強さを調整します
6. OBS を終了し、クラッシュしないことを確認します

## アーキテクチャ

### 接続方式

手書き FFI cdylib 方式を採用しています。OBS が要求するエクスポートシンボルを Rust の `#[no_mangle] pub extern "C" fn` で直接定義します。

```mermaid
graph LR
    OBS["OBS Studio (obs.dll)"] -->|"C ABI 呼び出し"| Plugin["sample-plugin-using-rust.dll"]
    Plugin -->|"FFI (obs.lib)"| OBS
```

エクスポートするシンボルは以下の 8 個です。

| シンボル | 役割 |
|---------|------|
| `obs_module_set_pointer` | OBS がモジュールポインタを渡す |
| `obs_module_ver` | API バージョンを返す |
| `obs_module_load` | モジュール初期化 (フィルタ登録) |
| `obs_module_unload` | モジュール終了処理 |
| `obs_module_set_locale` | ロケール設定 |
| `obs_module_free_locale` | ロケール解放 |
| `obs_module_text` | ロケール文字列検索 |
| `obs_current_module` | 現在のモジュールポインタ取得 |

### FFI 安全性

すべての `extern "C"` コールバックを `std::panic::catch_unwind` で保護し、Rust の panic が FFI 境界を越えないようにしています。すべての `unsafe` ブロックには `SAFETY:` コメントを付与しています。

## トラブルシュート

### OBS がプラグインを読み込まない

DLL のファイル名がハイフン区切り (`sample-plugin-using-rust.dll`) であることを確認してください。Cargo が出力するアンダースコア区切り (`sample_plugin_using_rust.dll`) のままでは OBS が認識しません。

### フィルタ一覧に表示されない

`data/effects/tint.effect` と `data/locale/en-US.ini` が正しいパスに配置されているか確認してください。OBS のログファイルにエラーメッセージが出力されている場合があります。

### ビルド時に obs.lib が見つからない

`sample-plugin-using-rust/.deps/lib/obs.lib` が存在するか確認してください。存在しない場合は、`sample-plugin-using-rust/` ディレクトリで CMake ビルドを実行し OBS SDK を取得してください。

## ライセンス

GPL-2.0 License。詳細は [LICENSE](LICENSE) を参照してください。

OBS Studio および obs-plugintemplate が GPL-2.0 で配布されており、本プロジェクトは `obs.lib` にリンクするため、同じく GPL-2.0 を採用しています。

## 更新履歴

### v0.1.0

- OBS プラグインの Rust 実装 (手書き FFI cdylib 方式)
- Tint Filter (映像フィルタ) の移植
- `catch_unwind` による panic 安全な FFI 境界
- ロケール対応 (en-US, ja-JP)
