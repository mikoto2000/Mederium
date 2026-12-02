# C4b-5 旧財務層・固定予算の整理

base main b506bd31e3dcf407800bc35a06c587be5fcc694c。R29〜32/AC77〜94・IMP-043/031/026の後継契約に従い、旧DB互換/移行を追加せず、現在のG2安全性を先に確認する。実LLM/有料APIは未許可・未実行。依頼全体のC4残部・超過承認・C5を継続する。

## G2の強制終了後の保全

旧crash/debt試験の撤去前に、現在のG2で本当の子プロセス終了を行う試験を追加した。所有UUID付きの新規temp directoryだけを使い、reserved/intent/claimed/partial/overrunの5段階で、DB・pool・lockのdestructorやcloseを通さずexit(71)する。HTTP/OS key/ユーザーDBには接続しない。

親プロセスはGeneration2Store::openによる通常の起動時復旧を2回行い、claim前の未送信予約だけの解放、claim済みUnknownの世界/E保留40、Worldのみ確定済み7/41の独立Energy精算、超過guard維持、Paused/intent=false、未完turnのinterrupted化/非公開、同ID再利用不可、新claimなしを確認する。5子プロセスを含む2 testsが成功。過去保存・直接ledger fixtureであり、C5の500正常turnへは数えない。

製品の復旧ロジックは変更しない。後継の対応は[旧契約との対応](FINANCIAL_MAPPING.md)へ記録し、参照がなくなった旧入口から小さく撤去する。全統合CI/merge/main回帰/cleanupは未実施。
