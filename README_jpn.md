<!-- =============================================================================
EH3D-CORE-LIBS
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_BANNER.svg" alt="EH3D-CORE-LIBS banner" width="100%">
</p>

# 📖 EH3D-CORE-LIBS

<p align="center"><a href="README.md">🇺🇸 English</a> | <a href="README_spa.md">🇪🇸 Español</a> | <a href="README_fra.md">🇫🇷 Français</a> | <a href="README_ita.md">🇮🇹 Italiano</a> | <a href="README_deu.md">🇩🇪 Deutsch</a> | <a href="README_zho.md">🇨🇳 中文</a> | 🇯🇵 <b>日本語</b> | <a href="README_por.md">🇵🇹 Português</a></p>

### EH3D Fabrication Suite のリーダー：Gerber RS-274X、Excellon ドリル ファイル、G コード。壊れたファイルにも寛容です

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.2.6-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
</p>

---

**正直さの確認 - 今日実際に動くもの：** 依存関係のない 3 つの Rust ライブラリで、Gerber（RS-274X）レイヤー、Excellon ドリル ファイル、G コード（GRBL・Marlin・PlanetCNC 方言のモーダル インタープリター）を読みます。壊れた入力や悪意ある入力を含む 790 件のテストがコンピューター上で動きます。さらに 2 つのライブラリが Gerber X2 と Excellon ファイルを日付やバージョンなしで書き出すため、同じ内容は常に同じバイト列になります。読み取りで書き戻して試しており、ビューアーや機械でそれらのファイルを開いたことはまだありません。リーダーはパニックせず、理解できなかった内容を行番号付きの診断として報告します。描画も工具経路の計算もせず、実際の製造ファイルの集まりでは試していません。スイートの 11 のプログラム（EH3D-AUTOLEVEL, EH3D-CAM-DEBUGGER, EH3D-GERBERVIEWER, EH3D-ISOCAM, EH3D-PHOENIX-CAD, EH3D-PHOENIX-CNC, EH3D-PHOENIX-LASER, EH3D-PHOENIX-PCB, EH3D-ROUTEPRO, EH3D-SERVER, EH3D-STENCILCAM）が使っていますが、ここにあるものは機械で動かしたことはありません。

---

> **安全性とセキュリティの現状：** これらのライブラリは安全装置ではありません。他人から送られる可能性のあるファイルを読み、壊れた入力や悪意ある入力でテストしていますが、読み込めたプログラムが検証済みのプログラムであるわけでは**ありません**。G コードを機械で安全に実行できるかどうかをここで判断することはなく、これで機械を制御したこともありません。

## 📋 ひと目で

| | |
|---|---|
| バージョン | `0.2.6` |
| 成熟度 | 機能する |
| テスト | 790 |
| 技術スタック | Rust |
| 実機での動作 | 該当なし：ファイル リーダーで、機械とは通信しません |

**移動先：** [概要](#-概要) · [アーキテクチャ](#-アーキテクチャ) · [クイックスタート](#-クイックスタート) · [テスト](#-テスト) · [構成](#-リポジトリの構成) · [関連](#-関連プロジェクト)

## 🚦 プロジェクトの状況

各行はこのリポジトリの一部分で、信号は今日どこまで進んでいるかを示します。計画ではなく、リポジトリが示せるもの（テスト、ビルド、実行）に基づいて書かれています。

🟢 完了・検証済み · 🟡 動作する（既知の制限あり） · 🟠 一部のみ、または未検証 · 🔴 未実装または動作しない

| 領域 | 状態 | ここでの意味 |
|---|---|---|
| Gerber リーダー | 🟡 | RS-274X：単位、座標フォーマット、アパーチャ、マクロ、リージョン、描画コマンドを読みます。今のところテスト ファイルのみで、実際の製造ファイルの集まりでは試していません。 |
| Excellon リーダー | 🟡 | 工具、穴、スロット、単純なルートをメートル法またはインチで読みます。今のところテスト ファイルのみです。 |
| G コード リーダー | 🟡 | GRBL・Marlin・PlanetCNC 方言のモーダル インタープリターが、円弧を含む絶対ミリメートルを出力します。工具径補正は呼び出し側の工具テーブルがあれば実行し（`interpret_compensated`）、なければ未対応として報告します。穴あけ以外の固定サイクルは未対応として報告されます。 |
| テスト | 🟡 | 790 件のテストが通ります（`cargo test`）：Gerber 132 件、Excellon 84 件、G コード 149 件、共有クレート 60 件、ラスター幾何 30 件、形状と 2D 幾何 103 件、純粋な CAM 115 件、Gerber ライター 21 件、Excellon ライター 26 件、3D モデルリーダー 35 件、HP-GL リーダー 23 件、ポストプロセッサ 9 件。壊れた入力や悪意ある入力と、合成ファイルのコーパスを含みます。 |
| セキュリティ | 🟡 | 他人から送られるファイルを前提に作られています。パニックせず、値を推測せず、問題は行番号付きの診断として返ります。独立したレビューはなく、G コードが安全に実行できるかの判断はここではしません。 |
| ジオメトリと HP-GL | 🟡 | 2D ジオメトリ（穴のあるリージョンのブーリアン、オフセット、太線、単純化、円弧の復元）は作成済みで、固定シードの乱数図形でテストしています。HP-GL・Bungard リーダーは作成済みで、同じプロットで EH3D-COMMON のリーダーと比較しています。 |
| 他のプログラムでの利用 | 🟡 | スイートの 11 のプログラム（EH3D-AUTOLEVEL, EH3D-CAM-DEBUGGER, EH3D-GERBERVIEWER, EH3D-ISOCAM, EH3D-PHOENIX-CAD, EH3D-PHOENIX-CNC, EH3D-PHOENIX-LASER, EH3D-PHOENIX-PCB, EH3D-ROUTEPRO, EH3D-SERVER, EH3D-STENCILCAM）がリーダーに依存しています。 |
| 実機 | 🟡 | 該当なし：ファイル リーダーで、機械とは通信しません。 |
| ドキュメント | 🟡 | 8 言語の README と、各リーダーが約束することとしないことを記した `docs/READERS.md`。`docs/UNIFICATION.md` はスイートの 2 組のリーダーを一つにする計画ですが、実施しませんでした。両方を残し、2 つの差分テストで一致を保ちます。 |

## 🎯 概要

* **Gerber リーダー**（`eh3d-parser-gerber`、RS-274X）：単位、ゼロ省略を含む座標フォーマット、アパーチャ（円、長方形、小判、多角形）とマクロ、リージョン、ステップ＆リピート、描画コマンド。フォーマットより桁数の多い座標は、推測せずに拒否します。
* **Excellon リーダー**（`eh3d-parser-excellon`）：直径・送り・回転数を持つ工具、穴、スロット（`G85`）、単純なルートを、メートル法またはインチで、先頭または末尾のゼロ省略に対応して読みます。フォーマットやゼロ省略を宣言しないファイルは一般的な値で読み、警告（`format-assumed`、`zeros-assumed`）を出します。プログラムはこれをエラーにできます。
* **G コード リーダー兼インタープリター**（`eh3d-parser-gcode`）：ワード、コメント、行番号、Marlin のチェックサム、コントローラーのモーダル状態（単位、距離モード、送り、スピンドル、工具）。すべての動きは円弧を含む絶対ミリメートルで出力され、切削長、早送り長、プログラムの外接ボックスも得られます。G81、G82、G83 の穴あけ固定サイクルは、プログラムが求めた場合にのみ（`interpret_with_cycles`）、それが表す動作として実行します。G73、G84、G85、G86、G89 は `interpret_with_more_cycles` でのみ実行します。工具径補正（G41 は左、G42 は右）は `interpret_compensated` で実行します。半径は呼び出し側の工具テーブルにある `D` 語のもので、それがないプログラムや全体として実行できないプログラムからは経路を一切出力しません。
* **ラスター幾何**（`eh3d-raster`）：長さの単位（`8mil`、`0.01in`、`0.2mm`）、グリッドの各セルから最も近い占有セルまでの正確なユークリッド距離、その距離が指定値になる線（簡略化と向き付け済み）。
* **レイヤーの形状**（`eh3d-geometry`）：円、長方形、長円、トラック、領域（ミリメートル、y が上向き）、それらの集合の外接矩形、そして Gerber レイヤーと Excellon ドリルファイルの形状への変換（描かれないものにはすべて注記が付く）。
* **純粋な CAM**（`eh3d-cam`）：グリッドに描いた銅箔、工具が切れない隙間の検査を伴う絶縁パス、強制パスと塗りつぶしパス、公差と設計ルールの検査、パスの順序と短縮、フィデューシャルによる位置合わせ、基板の変換、ソルダーマスクの開口、旧式の Gerber。ディスクからファイルを読まず、G コードも書きません。
* **失敗ではなく診断：** 各リーダーは重大度（情報、警告、エラー）とファイルの行番号を持つ行を返し、読み続けます。
* **2D ジオメトリ**（`eh3d-geometry`、依存関係なし）：穴のあるリージョン、面積・重心・向き、和・積・差・排他的論理和、公差付きオフセット、太線、Douglas-Peucker の単純化、短い線分の連なりからの円弧の復元。
* **部品の 3D モデル**（`eh3d-model3d`、依存なし）：VRML 2.0（`.wrl`）と STEP（配置と色を持つアセンブリを含む）を、整数ナノメートルの色付き三角形として読み込みます。サイズ・深さ・要素数に上限があります。テスト用に作ったファイルでのみ試しており、どの CAD プログラムとも比較していません。
* **HP-GL と Bungard のプロット リーダー**（`eh3d-parser-hpgl`）：ペン、ペンの上げ下げ、絶対座標と相対座標、弦に分割した円弧と円、ユーザー単位のスケーリングを、プロッタ単位（0.025 mm）のパスとして読みます。数値でないフィールド、対のない座標、切削内容を変える命令、記述どおりに適用されないスケーリングは、行番号付きで知らせます。ROUTEPRO と BUNGARD-GUI がこれまで使っていた EH3D-COMMON のリーダーと、パスごとに比較しています。ROUTEPRO、BUNGARD-GUI（ROUTEPRO 経由）、ISOCAM は、このリーダーでプロットを読みます。
* **ツールパスとポストプロセッサ**（`eh3d-post`）：機械に依存しない操作の一覧と、`キー = 値` の行で書く G コードのルールです。スクリプトは使いません。GRBL、LinuxCNC、Marlin は組み込みです。ルールのない操作、有限でない値、閉じない円弧、制御装置には長すぎる行があるとプログラム全体を拒否します。

## 🧩 EH3D での役割

EH3D-CORE-LIBS は、ファイルをスイートのプログラム（アイソレーション、ドリル、輪郭、レーザー、ステンシルの CAM とビューアー）が使うデータに変換します。画面も機械制御もありません。EH3D-COMMON の型を使う予定ですが、現在は 3 つのリーダーが単独で動き、EH3D-DRILLPRO はまだ独自の Excellon リーダーを持っています。

## 🏛️ アーキテクチャ

<p align="center">
  <img src="images/architecture.svg" alt="EH3D-CORE-LIBS のアーキテクチャ：誰が使い、何を持ち、何に依存するか" width="100%">
</p>

このリポジトリの各部分の関係：誰が使い、何を持ち、何に依存するか。図は `docs/architecture.json` から描かれ、コードと照合されます。

## 🖼️ スクリーンショット

<p align="center">
  <img src="images/screens/core-libs-01-tests.png" alt="ワークスペース全体のテスト実行結果（テストファイルごと）" width="100%">
</p>

<p align="center"><em>`cargo test --workspace` の実行結果：リーダー、ライター、ラスターと図形の幾何、純粋な CAM の 744 件のテストをテストファイルごとに並べたもので、すべて通ります。</em></p>

## ✨ 機能

* **依存関係ゼロ：** すべてのクレートは Rust の標準ライブラリだけを使います。
* **パニックしない：** テストでは、空のファイル、バイナリのゴミ、巨大な数値、閉じていないコメント、数千文字の行、有効なファイルのあらゆる先頭部分を各リーダーに与えます。
* **推測しない：** 宣言されたフォーマットに収まらない値は、それらしく丸めずに診断として拒否します。
* **すべてのコマンドが行番号を知っている：** Gerber の操作、Excellon の穴、G コードのブロックは、元のファイルの行番号を持ちます。
* **円弧を正しく：** G コード インタープリターは `I`/`J` または `R` の円弧、完全な円、絶対指定の円弧中心を扱い、存在し得ない円弧は報告して直線で描きます。
* **省略した内容について正直：** 未対応の機能（固定サイクル、工具テーブルのない工具径補正）はエラーとなりブロックは何も動かしません。問い合わせではない GRBL の `$` コマンド、二重に書かれた語、`G108`/`G95`、終了後のブロック、行から読み落とされるものはエラーとなり、読み方は GRBL に従います（`S1 000` は `S1000`）。
* **リーダーとライターに必要だった小さな機能：** 未定義の工具の穴は直径 0 で保持されず、`parse_with_units` は呼び出し側が指定した単位でドリルファイルを読み、`interpret_with` は求めに応じて `M3 S0` をレーザー消灯として読み、`emit` モジュールは数値と G コードファイルの標準ヘッダーを一通りの方法で書き、`resolution_warning` は工具に対して粗すぎるグリッドを知らせ、`Scene::is_lossy` はファイルの一部がシーンにないことを示します。

## 🔒 セキュリティと安全

リーダーは誰からのテキストでも受け取るため、設計は不注意または悪意のあるファイルを前提にしています。各行にテストがあります。

| 脅威 | 防御 |
|---|---|
| 壊れた、途中で切れた、またはバイナリのファイル | パニックなし：どんなテキストでも結果を返します。テストは有効なファイルをあらゆる位置で切り、ゴミを与えます |
| 宣言されたフォーマットに対して桁数が多すぎる数値、または異常な値 | `Error` 診断で拒否し、もっともらしい値に丸めたり切り詰めたりしません |
| 極端に長い 1 行 | G コード リーダーは 1 行を 512 文字（`MAX_LINE_CHARS`）で切り、その旨を報告します |
| インタープリターが扱わない G コード機能（固定サイクル、工具テーブルのない工具径補正） | `Error` 診断とし、そのブロックは何も動かさないため、プログラムが黙って誤読されることはありません |
| 壊れた Marlin の行 | チェックサムを検証し、不一致を報告します |
| 存在し得ない円弧（半径が弦の半分より小さい） | 報告し、直線で描きます |
| 危険なメモリ使用 | リーダーは依存関係のない安全な Rust だけで書かれ、監査すべき依存先がありません |

**防御していないこと：** 問題なく読めたプログラムは、検証済みのプログラムではありません。機械の限界、工具長、衝突の確認はここでは行わず、リーダーは独立したレビューを受けていません。脆弱性は非公開で報告してください（[SECURITY.md](SECURITY.md) 参照）。

## 🔌 インターフェース

| クレート | 入口 | 結果 |
|---|---|---|
| `eh3d-parser-gerber` | `parse(text)`、`decode_coordinate(text, format)` | `GerberFile`：単位、フォーマット、アパーチャ、マクロ、属性、`commands`、`ended`、`diagnostics` |
| `eh3d-parser-excellon` | `parse(text)`、`decode_coordinate(...)` | `ExcellonFile`：単位、ゼロ省略、`tools`、`drills`、`slots`、`routes`、`ended`、`diagnostics` |
| `eh3d-parser-gcode` | `parse(text, dialect)` のあと `interpret(&program)` | `Program`（ブロック）と `Trace`（ミリメートルのセグメント、外接ボックス、切削長と早送り長） |
| `eh3d-parser-hpgl` | `parse(text)`, `parse_bytes(bytes)` | `Plot`：`paths`（ペンとプロッタ単位の点）、`ignored`、`diagnostics` |
| `eh3d-post` | `post(&toolpath, &PostRules::grbl())`, `PostRules::parse(text)` | G コードの文字列、または安定したコードを持つ `PostError` |
| `eh3d-raster` | `parse_length(text, bare_unit)`、`distance_mm(on, w, h, res)`、続いて `loops(&grid, level)` | `Unit`、セルごとのミリメートル距離、ミリメートルの閉じたパス（`Loop`） |
| `eh3d-geometry` | `from_gerber(&file)`、`from_excellon(&file)`、続いて `scene.bounds()` | `Scene`（`Shape` と注記）とミリメートルの `Bounds` |
| `eh3d-cam` | `from_scene(&scene, margin, res)`、続いて `plan(&scene, &plan)` と `close_pieces(...)` | `Bitmap`、`Pass`（ミリメートルの閉じたパスと開いたパス）、`Hole`、検査の結果 |

3 つとも `Diagnostic { line, severity, code, message }`（`Severity` は `Info`、`Warning`、`Error`）と、`Error` があったかを尋ねる `is_clean()` を共有します。コマンドライン プログラム、ネットワーク アクセス、ファイル アクセスはなく、呼び出し側がテキストを渡してデータを受け取ります。 各診断には安定した `code`（`docs/DIAGNOSTICS.md` に一覧）があり、テキストではなく種類で絞り込めます。`parse_bytes` はバイト列からサイズ上限（256 MiB）付きでファイルを読み、UTF-8 でないテキストは警告付きで Latin-1 として読みます。単位の宣言がない Gerber ファイルはエラー `units-undeclared` で拒否します。単位のない Excellon ファイルは、警告 `units-missing` とともにミリメートルとして読みます。共有の型は内部クレート `eh3d-parser-common` にあり、各リーダーが再エクスポートします。

## ⚙️ 設定

リーダーに設定ファイルはありません。呼び出し側が選べるものと固定の上限は次のとおりです。

| 値 | 範囲 | 場所 |
|---|---|---|
| G コードの方言 | `Grbl`、`Marlin`、`PlanetCnc` | `parse` の第 2 引数 |
| G コード 1 行の長さ | 最大 512 文字。超えた分は切られ、報告されます | `crates/eh3d-parser-gcode/src/lib.rs` の `MAX_LINE_CHARS` |
| 単位 | ファイルから取得（Gerber は `MO`、Excellon は `METRIC` または `INCH`、G コードは `G20`/`G21`）。G コードの出力は常にミリメートル | リーダー |
| 座標フォーマット | ファイルから取得（Gerber は `FS`、Excellon は `FILE_FORMAT=i:d` またはヘッダー）。それより長い値はエラー | リーダー |
| ゼロ省略 | ファイルの指定に従い、先頭または末尾 | リーダー |

## 🚀 クイックスタート

安定版の Rust ツールチェーン（1.88 以降）が必要です。

```rust
use eh3d_parser_gcode::{interpret, parse, Dialect};

fn main() {
    let program = parse("G21\nG90\nG1 X10 Y0 F300\nM2\n", Dialect::Grbl);
    let trace = interpret(&program);
    println!("{} mm of cut, clean: {}", trace.cutting_length_mm, program.is_clean());
}
```

```bash
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
python -I tools/ci_validate.py
```

## 🧪 テスト

テストは 790 件です（`cargo test`、CI では Windows と Linux で実行）。Gerber 132 件、Excellon 84 件、G コード 149 件、共有クレート 60 件、ラスター幾何 30 件、形状と 2D 幾何 103 件、純粋な CAM 115 件、Gerber ライター 21 件、Excellon ライター 26 件、3D モデルリーダー 35 件、HP-GL リーダー 23 件です、ポストプロセッサ 9 件。21 個の小さな合成ファイルのコーパス（`tests/golden/`：インチとミリメートルの Gerber、`LZ`/`TZ`・スロット・ルート付きの Excellon、GRBL・Marlin・LinuxCNC 向けの G コード、CRLF、Latin-1、壊れたファイル）を各リーダーが読み、各ファイルの隣に置いた要約と比較します。`EH3D_REGENERATE=1 cargo test` で要約を書き直し、変更を diff で確認でき、同じファイルをミューテーション テストが何千通りにも壊します。典型的な銅箔レイヤーとメートル法ファイルが完全に読めること、省略された座標、2 種類のゼロ省略、スロット、ルート、インチからミリメートルへの変換、すべてのコマンドが行番号を持つこと、中心指定と半径指定の円弧、完全な円、モーダルな送りと動作、Marlin のチェックサム、未対応機能が推測されず報告されること、そして壊れた入力（ゴミ、切り取った先頭部分、非常に長い行でもパニックしない）を検査します。CI は `cargo fmt --check`、警告をエラーとする `cargo clippy`、`python -I tools/ci_validate.py` も実行します。さらに、14 枚の基板（27 ファイル、`tests/corpus/`）の第 2 のコーパスを、Altium・Allegro・EAGLE・KiCad の方言と規格の各機能ごとにテストが書き出します。マニフェスト（出所、ライセンス、SHA-256）と、各ファイルの正規化した読み取り結果をスナップショットとして持ち、スイートの他の Gerber リーダーをこのリーダーへ移す際の安全網になります。2D ジオメトリは、自身のコードを使わないオラクル（長方形の和の面積をセルごとに数える、4 つの演算の間の恒等式、円弧の半径の式）で検証し、3 つのリーダーの `tests/field_errors.rs` は他の CAM プログラムが現場で起こした不具合を押さえます。

## 🏗️ ビルドとリリース

バージョンは `Cargo.toml`（ワークスペース）、`eh3d.project.json`、そしてワークスペース経由で 各クレートにあり、各バージョンには [CHANGELOG.md](CHANGELOG.md) の項目があります。リリースは GitHub で公開されます。クレートはこのリポジトリから利用し、crates.io にはありません。

## 📂 リポジトリの構成

<p align="center">
  <img src="images/repository-structure.svg" alt="EH3D-CORE-LIBS のリポジトリ構成" width="100%">
</p>

<details>
<summary>ツリーのテキスト版</summary>

```text
EH3D-CORE-LIBS/
├── crates/
│   ├── eh3d-parser-common/                      3 つが共有するもの：診断コード、単位、数値、バイト列
│   ├── eh3d-parser-gerber/                      Gerber RS-274X リーダー
│   ├── eh3d-parser-excellon/                    Excellon ドリル ファイル リーダー
│   ├── eh3d-parser-gcode/                       G コード リーダーとモーダル インタープリター
│   ├── eh3d-parser-hpgl/                        HP-GL と Bungard のプロット リーダー
│   ├── eh3d-raster/                             ラスター幾何
│   ├── eh3d-geometry/                           レイヤーの幾何
│   ├── eh3d-cam/                                純粋な CAM
│   ├── eh3d-writer-gerber/                      Gerber X2 ライター
│   ├── eh3d-writer-excellon/                    Excellon ライター
│   ├── eh3d-model3d/                            部品の 3D モデル：VRML 2.0 と、アセンブリと色を持つ STEP
│   └── eh3d-post/                               ツールパスと宣言的な G コード ポストプロセッサ
├── docs/                                        READERS.md：各リーダーの約束としないこと、API.md：プログラムが頼れるもの、MIGRATION.md：他の Gerber リーダーをこれに移す計画、DIAGNOSTICS.md：診断コード、2 つの図のデータ
├── tests/                                       合成のサンプル ファイルと期待される要約
├── tools/                                       CI と README のチェック、図のツール
├── images/                                      バナーとアーキテクチャ・リポジトリ構成の図
├── .github/                                     CI とリリースのワークフロー、Issue と PR のテンプレート
├── eh3d.project.json                            マニフェスト：バージョン、役割、成熟度、ビルドコマンド
├── Cargo.toml Cargo.lock                        ワークスペースと固定された依存関係
├── rust-toolchain.toml                          固定されたRustツールチェーン
├── CHANGELOG.md                                 各バージョンの変更点
├── AGENTS.md                                    リポジトリを変更する人のための規則
├── SECURITY.md SUPPORT.md                       脆弱性の報告方法と問い合わせ先
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   貢献方法、行動規範、ライセンス
```

</details>

## 🗺️ ロードマップと既知の制限

**現時点で分かっている制限**

* リーダーはテスト ファイルでしか試しておらず、実際の製造ファイルの集まりでは試していません。
* 固定サイクル（`G81`..`G89`）と、工具テーブルのない `G41`/`G42` はエラーです。工具長補正とプローブ サイクルは読みますが、位置への影響は追跡しません。`G92`、`G28`/`G30`、`G53`、`G54`..`G59` は `interpret_coordinates` だけが追跡します（他のリーダーは `G55`..`G59`、`G92.1`、`G92.2` を `origin-changed` で警告します）。円弧は XY 平面のみです。
* 工具径補正（G41、G42）を実行するのは `interpret_compensated` だけで、XY 平面に限り、隣り合う動作どうしのみを検査します。G81・G82・G83 以外の固定サイクルは実行しません。
* スイートの 11 のプログラムがリーダーを使っていますが、リーダーは独立したレビューを受けていません。

**次のステップ**

* 3 つのリーダーを実際のファイルの集まりで試し、見つかった問題を直す。
* PHOENIX-PCB と EH3D-GERBERVIEWER の Gerber リーダーを、コーパスのスナップショットを安全網としてこちらに移す（`docs/MIGRATION.md`）。
* EH3D-DRILLPRO と CAM プログラムが、独自のものではなくこのリーダーを使うようにする。

## 🌍 言語

README とテキストは、英語、スペイン語、フランス語、イタリア語、ドイツ語、中国語、日本語、ヨーロッパポルトガル語で提供されています。

## 🔗 関連プロジェクト

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON)：スイートのプロジェクト コンテナと機械の型。公開済み
* [EH3D-DRILLPRO](https://github.com/JuanenRac/EH3D-DRILLPRO)：ドリル プログラム。現在は独自の Excellon リーダーを持っています
* [EH3D-ISOCAM](https://github.com/JuanenRac/EH3D-ISOCAM)：Gerber リーダーを使ったアイソレーション切削
* [EH3D-CAM-DEBUGGER](https://github.com/JuanenRac/EH3D-CAM-DEBUGGER)：このリーダーが解釈する G コードのシミュレーション

## 📚 ドキュメント

* [各リーダーが約束すること](docs/READERS.md)：保証、診断、行わないこと。
* [他のプログラムが土台にできる API](docs/API.md)：2 つの手順、公開項目、保証。
* [他の Gerber リーダーをこれに移す](docs/MIGRATION.md)：先に通すべきスナップショット テストを含む、手順ごとの計画。
* [Gerber 用と Excellon 用のリーダーを一つに](docs/UNIFICATION.md)：このリポジトリと EH3D-COMMON のリーダーを一つにする計画（実施せず）：両方を残し、差分テストで確認します。
* [変更履歴](CHANGELOG.md)
* [スコープ](docs/SCOPE.md)： このプログラムの目的、行わないこと、決して判断しないこと。
* [要件](docs/REQUIREMENTS.md)： 機能の一覧、それぞれの状態、それを示すテスト。
* [状況](docs/STATUS.md)： 存在するもの、足りないもの、まだ未決のこと。
* [まだ対象外](docs/NOT_YET.md)： このバージョンに含めなかった良いアイデア。
* [リポジトリ変更の規則](AGENTS.md)： リポジトリを変更する人のための規則。

## 🤝 コントリビュートとコミュニティ

* プルリクエストの前に `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`、`python -I tools/ci_validate.py` を実行し、すべて通してください。[CONTRIBUTING.md](CONTRIBUTING.md) と[行動規範](CODE_OF_CONDUCT.md)を参照してください。
* README は 8 言語あります。文章を変更するときは 8 つのファイルすべてを変更し、2 つの図は `docs/architecture.json` と `docs/structure.json` から `tools/make_architecture.py` と `tools/make_structure.py` で描画します。
* リーダーはパニックしてはならず、推測してもなりません。新しいケースには壊れた入力のテストが必要で、未対応の機能は黙って飛ばさず報告します。
* 脆弱性は非公開で報告してください：[SECURITY.md](SECURITY.md)。質問、アイデア、報告：electrohobby3d@gmail.com（[SUPPORT.md](SUPPORT.md)）。

## 👤 作者

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 ライセンス

ソフトウェア：GPL-3.0-or-later。[LICENSE](LICENSE) を参照。スイートのハードウェア設計には CERN OHL-S を使います。
