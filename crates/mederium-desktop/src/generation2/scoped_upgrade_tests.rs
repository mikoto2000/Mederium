use super::*;
use crate::{resident_transfer::ResidentOrigin, resource_ledger::SCHEMAS};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{sqlite::SqliteConnectOptions, Connection, SqliteConnection};
use uuid::Uuid;

#[tokio::test]
async fn scope_upgrade_preserves_legacy_canonical_h1_and_rolls_back_conflicting_history() {
    for (previous, contradictory, no_place) in [
        (52, false, false),
        (53, false, false),
        (78, false, false),
        (79, false, false),
        (80, false, false),
        (52, true, false),
        (53, false, true),
    ] {
        let root =
            std::env::temp_dir().join(format!("mederium-observation-upgrade-{}", Uuid::new_v4()));
        let directory = root.join("generation-2");
        std::fs::create_dir_all(&directory).unwrap();
        let options = SqliteConnectOptions::new()
            .filename(directory.join("mederium.db"))
            .create_if_missing(true);
        let mut old = SqliteConnection::connect_with(&options.clone().foreign_keys(false))
            .await
            .unwrap();
        sqlx::query("CREATE TABLE resource_schema (generation INTEGER NOT NULL CHECK(generation=2),version INTEGER PRIMARY KEY,source TEXT NOT NULL) STRICT")
            .execute(&mut old).await.unwrap();
        for (index, &source) in SCHEMAS[..previous].iter().enumerate() {
            sqlx::raw_sql(source).execute(&mut old).await.unwrap();
            sqlx::query("INSERT INTO resource_schema VALUES(2,?,?)")
                .bind(index as i64 + 1)
                .bind(source)
                .execute(&mut old)
                .await
                .unwrap();
        }
        let (store_id, live, retired, place, agent, turn, event) = (
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
        );
        sqlx::query("INSERT INTO resource_store_identity VALUES(1,?)")
            .bind(store_id.to_string())
            .execute(&mut old)
            .await
            .unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Stopped'")
            .execute(&mut old)
            .await
            .unwrap();
        for (id, name) in [(retired, "削除済み"), (live, "現役")] {
            sqlx::query("INSERT INTO worlds VALUES(?,1,1,?)")
                .bind(id.to_string())
                .bind(
                    json!({"id":id,"revision":1,"name":name,"markdown":name,"intervalSeconds":180})
                        .to_string(),
                )
                .execute(&mut old)
                .await
                .unwrap();
            if id == retired {
                sqlx::query("INSERT INTO world_purge_guard VALUES(1,?)")
                    .bind(id.to_string())
                    .execute(&mut old)
                    .await
                    .unwrap();
                sqlx::query("UPDATE worlds SET singleton=NULL,data=json_object('id',id,'revision',revision) WHERE id=?")
                    .bind(id.to_string()).execute(&mut old).await.unwrap();
                sqlx::query("DELETE FROM world_purge_guard")
                    .execute(&mut old)
                    .await
                    .unwrap();
            }
        }
        if !no_place {
            sqlx::query("INSERT INTO places VALUES(?,1,?,?)")
            .bind(place.to_string())
            .bind(live.to_string())
            .bind(
                json!({"id":place,"worldId":live,"revision":1,"name":"元の場","markdown":"元の場"})
                    .to_string(),
            )
            .execute(&mut old)
            .await
            .unwrap();
        }
        sqlx::query("INSERT INTO agents VALUES(?,1,?,NULL,?)").bind(agent.to_string()).bind(live.to_string())
            .bind(json!({"id":agent,"worldId":live,"revision":1,"name":"本人","markdown":"本人","modelProfileId":null}).to_string())
            .execute(&mut old).await.unwrap();
        let archive = if contradictory {
            json!({"worldId":retired,"placeId":place})
        } else if previous >= 78 {
            json!({"worldId":live,"placeId":place})
        } else {
            json!({})
        };
        sqlx::query("INSERT INTO simulation_turns VALUES(?,77,?,?,'spoken',NULL)")
            .bind(turn.to_string())
            .bind(archive.to_string())
            .bind(json!([agent]).to_string())
            .execute(&mut old)
            .await
            .unwrap();
        sqlx::query("INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES(?,?,'Place','UtterancePublished',json_object('text','確定した経験'))")
            .bind(event.to_string()).bind(turn.to_string()).execute(&mut old).await.unwrap();
        sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
            .bind(agent.to_string())
            .bind(turn.to_string())
            .execute(&mut old)
            .await
            .unwrap();
        sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
            .bind(agent.to_string())
            .bind(event.to_string())
            .execute(&mut old)
            .await
            .unwrap();
        let text = "確定した経験";
        let body = format!("[E077] {text}");
        let hash = |value: &str| format!("{:x}", Sha256::digest(value.as_bytes()));
        let entries = json!([{"turn":77,"start":7,"end":body.len(),"checksum":hash(text),
            "origins":[{"event":event,"subject":null}]}])
        .to_string();
        sqlx::query("INSERT INTO memory_jobs(id,agent_id,expected_head_revision,source_turn_count,compacted_through,context_json,snapshot_hash,status) VALUES('legacy-h1',?,0,1,77,?,'fixture','Committed')")
            .bind(agent.to_string()).bind(json!({"prompt_revision":crate::memory::h1::REVISION}).to_string()).execute(&mut old).await.unwrap();
        sqlx::query("INSERT INTO memory_sources(id,job_id,ordinal,kind,turn_number,text,content_hash) VALUES('legacy-source','legacy-h1',0,'PreviousSummary',0,?,?)")
            .bind(&body).bind(hash(&body)).execute(&mut old).await.unwrap();
        sqlx::query("INSERT INTO memory_h1_results VALUES('legacy-source',?,?,?)")
            .bind(crate::memory::h1::SELECTION)
            .bind(&entries)
            .bind(hash(&entries))
            .execute(&mut old)
            .await
            .unwrap();
        sqlx::query("INSERT INTO memory_heads VALUES(?,1,'legacy-source',77)")
            .bind(agent.to_string())
            .execute(&mut old)
            .await
            .unwrap();
        old.close().await.unwrap();

        if contradictory || no_place {
            assert!(Generation2Store::open(&root).await.is_err());
            let mut unchanged = SqliteConnection::connect_with(&options).await.unwrap();
            let state: (i64, i64, String, String) = sqlx::query_as(
                "SELECT (SELECT max(version) FROM resource_schema),compacted_through,text,entries
                 FROM memory_heads h JOIN memory_sources s ON s.id=h.summary_source_id JOIN memory_h1_results r ON r.source_id=s.id"
            ).fetch_one(&mut unchanged).await.unwrap();
            assert_eq!(state, (previous as i64, 77, body, entries));
            unchanged.close().await.unwrap();
        } else {
            let upgraded = Generation2Store::open(&root).await.unwrap();
            let timeline = upgraded.player_snapshot().await.unwrap().timeline;
            assert_eq!(timeline[0].turn_number, 1);
            assert_eq!(timeline[0].text, text);
            let mut tx = upgraded.resources().pool.begin().await.unwrap();
            let captured = crate::memory::transfer_snapshot::capture_in(
                &mut tx,
                &agent.to_string(),
                &ResidentOrigin {
                    store_id,
                    world_id: live,
                    place_id: Some(place),
                    resident_id: agent,
                },
                false,
            )
            .await
            .unwrap()
            .memory;
            assert_eq!(captured.compacted_through, 77);
            assert_eq!(captured.canonical, body);
            assert_eq!(captured.blocks[0].origin.turn_id, turn);
            assert_eq!(captured.blocks[0].origin.place_id, place);
            assert_eq!(captured.blocks[0].events[0].event_id, event);
            tx.commit().await.unwrap();
            upgraded.close().await;
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
