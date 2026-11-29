# リリース方針

## 開発用Alpha

Phase 3のPlayable Alpha、Phase 4のMemory AlphaはWindows先行の開発用アプリと再現可能なbuild/起動/初期設定/遊び方/体験評価手順を成果物とする。一般公開・installer・署名・公証は今回対象外。バイナリや秘密はGitへ追加しない。mock/実接続/対応確認済みモデル/未解放gateを明記し、未検証の実LLM互換性を対応済みと表示しない。全体UIはP5、公開品質はP6を維持する。

## Phase 0 の制限

[V06/V07](../verification/phase-0/README.md)はWindows debug最小probeのbuild/runのみ。installer/署名/公証/native E2E/他OS/ARM64/実releaseは未実施。Linuxのglib問題をG6で解決するまでLinux native実行・配布禁止。対応OSの企画は維持し、未検証OSを対応済みと公表しない。署名資格と費用は調達時に判断する。

確定: MIT、無料、Tauri の対応デスクトップ OS（Windows/macOS/Linux）のビルド済み成果物を GitHub Releases で配布。利用者の推論費用は自己負担。モバイルは MVP 対象外の提案。

候補: Windows MSI/NSIS、macOS DMG/App、Linux AppImage/deb/rpm。x86_64/ARM64 の対応範囲、ランナー、OSキーストア互換性、署名・公証費用、未署名警告、実機検証を基本設計で確認。無償配布が全OSで円滑に行えることは未検証。

GitHub Actions でタグからビルド、テスト、成果物と SHA-256、リリースノートを作成し、承認後に公開する案。自動アップデート・署名は未決。秘密のCI登録と権限最小化を徹底する。名称・商標・著作権表示を公開前に確認する。

## 基本設計時の推奨配布マトリクス（Q03、未承認）

| OS/CPU候補 | 最初の成果物候補 | 出荷前の条件 |
|---|---|---|
| Windows 11 x86_64 | NSIS installer | WebView2の有無/導入、Credential Manager、sleep、署名とSmartScreen動作を実機確認 |
| macOS Apple Silicon | App + DMG | 最小OS版確定、Keychain、署名/公証とGatekeeper、インストール/更新実機確認 |
| Linux Ubuntu LTS x86_64 | deb + AppImage | 最小distro/WebKitGTK依存、Secret Service未提供、sandbox/起動、desktop統合を確認 |

Windows ARM64/macOS Intel/Linux ARM64、MSI/rpmは検証能力を確認して追加判定する。デスクトップ3OS方針は維持し、一部OSが未検証なら3OS達成とせず、MVPリリース未完了または検証限定版と明示する。最小OS/CPU詳細はPhase 0で記録する。

## リリースゲート

Phase 6完了→対象commitの通常回帰/3OS実機→依存/秘密/脅威レビュー→名称/識別子/権利確認→タグ→最小権限CIで成果物生成→署名/公証/検証→checksum/SBOM/notice/release notes→人による承認→GitHub Releases公開。タグ・commit・成果物digestを対応づける。証明書/公証の費用は未見積り、必要なcredentialは専用環境と承認付きsecretで保管しログへ出さない。

署名費用/資格情報が不足なら無署名を黙って出荷せず、警告と利用者導線を実機確認し配布方針を再判断する。固定運営費ゼロの原則と署名費用の緊張はQ03に残す。自動updateはMVPで無効を推奨し、手動release導線と更新前backupを用意する。

PRのCIはread権限を基本とし、外部PRから署名secretやrelease権限に到達させない。公開jobだけcontents:write等の必要権限を与える。checksumだけで改ざん耐性を完成とせず、署名状態・既知制約・復元互換性・全実機環境をrelease notesに記載する。

障害時は配布停止/既知問題掲示/修正版を作る。DB downgradeは行わず、更新前backupからの復元と旧版起動可否を案内する。旧archiveから予算を復元しない制約はEXPORT_FORMATを維持する。今回、ビルド・署名・公証・公開は全て未実施。

## 初期配布と将来提供の区別

今回の初期出荷対象はTauriデスクトップ3OSのみ。Web静的hosting/ブラウザ実行/WASM/PWA/任意cloud同期は企画候補で、native releaseに含めない。[ADR0001](../adr/0001-adopt-tauri.md)を撤回せず、依存境界は[ADR0009](../adr/0009-platform-independence.md)を適用する。Webのbrowser/security/hosting方針は将来別release gateで決定する。

## v0.6 追加リリース条件

通常releaseのdebug module/command/ACL/trace writer不在と直接呼出拒否を実成果物で確認。開始後MEMORYと内面を通常IPC/購読で返さず、通常save/復旧/会計は維持。ファンタジー意匠のkeyboard/200%/contrast/狭幅、font/icon/素材licenseを検証。defaults変更で予算付与/実行/turn内model混在なし、接続結果/方式可否を過大表示しない。DEV識別/保存先は採否後OS別確認。商標Q51は正式公開前の未決、名称変更等は今回行わない。
