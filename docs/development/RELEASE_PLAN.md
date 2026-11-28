# リリース方針

確定: MIT、無料、Tauri の対応デスクトップ OS（Windows/macOS/Linux）のビルド済み成果物を GitHub Releases で配布。利用者の推論費用は自己負担。モバイルは MVP 対象外の提案。

候補: Windows MSI/NSIS、macOS DMG/App、Linux AppImage/deb/rpm。x86_64/ARM64 の対応範囲、ランナー、OSキーストア互換性、署名・公証費用、未署名警告、実機検証を基本設計で確認。無償配布が全OSで円滑に行えることは未検証。

GitHub Actions でタグからビルド、テスト、成果物と SHA-256、リリースノートを作成し、承認後に公開する案。自動アップデート・署名は未決。秘密のCI登録と権限最小化を徹底する。名称・商標・著作権表示を公開前に確認する。
