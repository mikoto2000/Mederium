//! SQLite mapping of turn events and allowlisted personal experience.
use crate::storage::SqliteStore;
use mederium_domain::{configuration::AgentId, turn::Lifecycle, Error};
use mederium_engine::turn::{Decision, Experience, Outcome, TurnMachine, TurnSnapshot};
use serde::Serialize;
use serde_json::{json, Value};
use sqlx::{Row, Sqlite, Transaction};
use std::collections::BTreeSet;

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
fn encoded(value: &impl Serialize) -> Result<String, Error> {
    serde_json::to_string(value).map_err(|_| Error::InvalidInput)
}
pub(crate) fn outcome_name(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Spoken => "spoken",
        Outcome::Silent => "silent",
        Outcome::Failed => "failed",
        Outcome::Interrupted => "interrupted",
    }
}
pub(crate) fn experience_payload(e: &Experience) -> (&'static str, Value) {
    match e {
        Experience::Public(text) => ("Public", json!({"text":text})),
        Experience::OwnReflection(text) => ("SelfReflection", json!({"ownReflection":text})),
        Experience::MemorySummary(text) => ("MemorySummary", json!({"memorySummary":text})),
        Experience::OwnDecision(d) => (
            "SpeakingIntentDeclared",
            json!({"wantsToSpeak":d.wants,"speakingDesire":d.desire,"reason":d.reason,"currentActivity":d.current_activity}),
        ),
        Experience::OwnLottery { won } => (
            if *won {
                "SpeakingRightGranted"
            } else {
                "SpeakingRightDenied"
            },
            json!({"won":won}),
        ),
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishedEvent {
    pub speaker_id: Option<String>,
    pub sequence: i64,
    pub turn_number: i64,
    pub kind: String,
    pub text: String,
    pub speaker: Option<String>,
}
#[derive(Serialize)]
pub struct ThemeNotice {
    pub id: String,
    pub text: String,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Membership {
    pub agent_id: String,
    pub present: bool,
    pub revision: i64,
}

impl SqliteStore {
    pub async fn current_activity(&self, agent: &str) -> Result<Option<String>, Error> {
        sqlx::query_scalar("SELECT text FROM current_activities WHERE agent_id=?")
            .bind(agent)
            .fetch_optional(&self.pool)
            .await
            .map_err(storage)
    }
    pub async fn save_lifecycle(&self, state: Lifecycle, intent: bool) -> Result<(), Error> {
        if intent && !matches!(state, Lifecycle::Running | Lifecycle::BudgetWaiting) {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if intent {
            Self::check_guard(&mut tx).await?;
        }
        sqlx::query("UPDATE checkpoint SET lifecycle=?,run_intent=? WHERE singleton=1")
            .bind(format!("{state:?}"))
            .bind(intent)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    pub async fn memberships(&self) -> Result<Vec<Membership>, Error> {
        let rows =
            sqlx::query("SELECT agent_id,present,revision FROM memberships ORDER BY agent_id")
                .fetch_all(&self.pool)
                .await
                .map_err(storage)?;
        Ok(rows
            .iter()
            .map(|r| Membership {
                agent_id: r.get(0),
                present: r.get(1),
                revision: r.get(2),
            })
            .collect())
    }
    pub async fn set_member(
        &self,
        command: &str,
        agent: &str,
        present: bool,
        revision: i64,
    ) -> Result<(), Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        apply_member(
            &mut tx,
            command,
            agent,
            present,
            revision,
            revision.checked_add(1).ok_or(Error::Overflow)?,
        )
        .await?;
        tx.commit().await.map_err(storage)
    }
    pub async fn queue_theme(&self, command: &str, text: &str) -> Result<(), Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        apply_theme(&mut tx, command, text).await?;
        tx.commit().await.map_err(storage)
    }
    pub async fn begin_simulation_turn(
        &self,
        id: &str,
        snapshot: &TurnSnapshot,
    ) -> Result<i64, Error> {
        if id.is_empty() || snapshot.agents.is_empty() {
            return Err(Error::InvalidInput);
        }
        let ids: Vec<_> = snapshot.agents.iter().map(|a| a.id.clone()).collect();
        let unique: BTreeSet<_> = ids.iter().collect();
        if unique.len() != ids.len() {
            return Err(Error::InvalidInput);
        }
        let archive = encoded(
            &json!({"world":snapshot.world,"place":snapshot.place,"agents":snapshot.agents.iter().map(|a| json!({"id":a.id,"name":a.name,"soul":a.soul,"energy":a.energy,"currentActivity":a.current_activity})).collect::<Vec<_>>()}),
        )?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        // Check duplicate identity before lifecycle: interrupted IDs stay unusable.
        let duplicate: i64 = sqlx::query_scalar("SELECT count(*) FROM simulation_turns WHERE id=?")
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        if duplicate != 0 {
            return Err(Error::Conflict);
        }
        no_active_turn(&mut tx).await?;
        Self::check_guard(&mut tx).await?;
        let checkpoint: (String, bool) =
            sqlx::query_as("SELECT lifecycle,run_intent FROM checkpoint WHERE singleton=1")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if checkpoint != ("Running".into(), true) {
            return Err(Error::Conflict);
        }
        let members: BTreeSet<String> =
            sqlx::query_scalar::<_, String>("SELECT agent_id FROM memberships WHERE present=1")
                .fetch_all(&mut *tx)
                .await
                .map_err(storage)?
                .into_iter()
                .collect();
        if members != ids.iter().cloned().collect() {
            return Err(Error::Conflict);
        }
        let previous: i64 =
            sqlx::query_scalar("SELECT COALESCE(max(number),0) FROM simulation_turns")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        let number = previous.checked_add(1).ok_or(Error::Overflow)?;
        sqlx::query(
            "INSERT INTO simulation_turns(id,number,snapshot,participant_ids) VALUES(?,?,?,?)",
        )
        .bind(id)
        .bind(number)
        .bind(archive)
        .bind(encoded(&ids)?)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        for agent in &ids {
            sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
                .bind(agent)
                .bind(id)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        let pending = sqlx::query(
            "SELECT kind,text,subject_agent_id FROM publication_pending ORDER BY sequence",
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?;
        for row in pending {
            let kind: String = row.get(0);
            let text: String = row.get(1);
            let subject: Option<String> = row.get(2);
            let world_text = match kind.as_str() {
                "ThemeIntroduced" => format!("テーマ: {text}"),
                "AgentJoined" => format!("{text}が場に加わった。"),
                "AgentLeft" => format!("{text}が場を離れた。"),
                _ => return Err(Error::Storage),
            };
            append_event(
                &mut tx,
                id,
                subject.as_deref(),
                "Place",
                &kind,
                json!({"text":world_text}),
                &ids,
            )
            .await?;
        }
        sqlx::query("DELETE FROM publication_pending")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(number)
    }
    pub async fn commit_simulation_turn(
        &self,
        id: &str,
        machine: &TurnMachine,
    ) -> Result<(), Error> {
        let tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        self.commit_simulation_turn_in(tx, id, machine).await
    }
    /// Acquire the write boundary before validating a power-sensitive proposal.
    /// A completed transaction is never rewritten; its receipt remains authoritative.
    #[cfg(test)]
    pub(crate) async fn commit_simulation_turn_checked(
        &self,
        id: &str,
        machine: &mut TurnMachine,
        current: impl FnOnce() -> bool + Send,
    ) -> Result<(), Error> {
        crate::profile::measure(
            crate::profile::Operation::TurnCommit,
            crate::profile::Ids::turn(id),
            async {
                let tx = self
                    .pool
                    .begin_with("BEGIN IMMEDIATE")
                    .await
                    .map_err(storage)?;
                if !current() {
                    machine.interrupt_unpublished();
                }
                self.commit_simulation_turn_in(tx, id, machine).await
            },
        )
        .await
    }
    async fn commit_simulation_turn_in(
        &self,
        mut tx: Transaction<'_, Sqlite>,
        id: &str,
        machine: &TurnMachine,
    ) -> Result<(), Error> {
        let outcome = outcome_name(machine.outcome().ok_or(Error::Conflict)?);
        let private = machine.private_experiences();
        let result = encoded(
            &json!({"outcome":outcome,"utterance":machine.utterance(),"activities":machine.activity_updates(),"private":private.iter().map(|p|{let (kind,payload)=experience_payload(&p.experience);json!({"agent":p.agent_id,"kind":kind,"payload":payload})}).collect::<Vec<_>>()}),
        )?;
        let (participants, terminal): (String, Option<String>) = sqlx::query_as(
            "SELECT participant_ids,terminal_result FROM simulation_turns WHERE id=?",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if let Some(old) = terminal {
            return if old == result {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        let ids: Vec<String> = serde_json::from_str(&participants).map_err(|_| Error::Storage)?;
        for (agent, text) in machine.activity_updates() {
            if !ids.contains(&agent) {
                return Err(Error::Conflict);
            }
            let name: String = sqlx::query_scalar("SELECT json_extract(value,'$.name') FROM simulation_turns,json_each(snapshot,'$.agents') WHERE simulation_turns.id=? AND json_extract(value,'$.id')=?")
                .bind(id).bind(&agent).fetch_one(&mut *tx).await.map_err(storage)?;
            sqlx::query("INSERT INTO current_activities(agent_id,text,turn_id) VALUES(?,?,?) ON CONFLICT(agent_id) DO UPDATE SET text=excluded.text,turn_id=excluded.turn_id")
                .bind(&agent).bind(&text).bind(id).execute(&mut *tx).await.map_err(storage)?;
            append_event(
                &mut tx,
                id,
                Some(&agent),
                "Place",
                "ActivityChanged",
                json!({"text":format!("{name}: {text}"),"currentActivity":text}),
                &ids,
            )
            .await?;
        }
        for p in private {
            if !ids.contains(&p.agent_id) {
                return Err(Error::Conflict);
            }
            let (kind, payload) = experience_payload(&p.experience);
            append_event(
                &mut tx,
                id,
                Some(&p.agent_id),
                "Self",
                kind,
                payload,
                std::slice::from_ref(&p.agent_id),
            )
            .await?;
        }
        if let Some((speaker, text)) = machine.utterance() {
            if !ids.iter().any(|id| id == speaker) || outcome != "spoken" {
                return Err(Error::Conflict);
            }
            let name: String = sqlx::query_scalar("SELECT json_extract(value,'$.name') FROM simulation_turns,json_each(snapshot,'$.agents') WHERE simulation_turns.id=? AND json_extract(value,'$.id')=?")
                .bind(id).bind(speaker).fetch_one(&mut *tx).await.map_err(storage)?;
            append_event(
                &mut tx,
                id,
                Some(speaker),
                "Place",
                "UtterancePublished",
                json!({"text":text,"speaker":name}),
                &ids,
            )
            .await?;
        } else if outcome == "silent" {
            append_event(
                &mut tx,
                id,
                None,
                "Place",
                "SilenceRecorded",
                json!({"text":"場は静かだった。"}),
                &ids,
            )
            .await?;
        }
        sqlx::query("UPDATE simulation_turns SET outcome=?,terminal_result=? WHERE id=? AND outcome IS NULL")
            .bind(outcome).bind(result).bind(id).execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    pub async fn turn_outcome(&self, id: &str) -> Result<Option<String>, Error> {
        sqlx::query_scalar("SELECT outcome FROM simulation_turns WHERE id=?")
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .map_err(storage)
    }
    pub async fn simulation_timeline(&self, limit: u32) -> Result<Vec<PublishedEvent>, Error> {
        let rows = sqlx::query("SELECT e.sequence,t.number,e.kind,e.payload,e.subject_agent_id FROM simulation_events e JOIN simulation_turns t ON t.id=e.turn_id WHERE e.visibility='Place' ORDER BY e.sequence DESC LIMIT ?")
            .bind(limit.min(1000)).fetch_all(&self.pool).await.map_err(storage)?;
        let mut events = vec![];
        for row in rows.into_iter().rev() {
            let payload: Value =
                serde_json::from_str(&row.get::<String, _>(3)).map_err(|_| Error::Storage)?;
            events.push(PublishedEvent {
                speaker_id: row.get(4),
                sequence: row.get(0),
                turn_number: row.get(1),
                kind: row.get(2),
                text: payload["text"].as_str().ok_or(Error::Storage)?.into(),
                speaker: payload["speaker"].as_str().map(str::to_owned),
            });
        }
        Ok(events)
    }
    /// Player-only receipt projection; never an input to a resident's memory.
    /// Both lists use one read transaction so publication replaces its receipt.
    pub async fn observer_timeline(
        &self,
        limit: u32,
    ) -> Result<(Vec<PublishedEvent>, Vec<ThemeNotice>), Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let rows = sqlx::query("SELECT e.sequence,t.number,e.kind,e.payload,e.subject_agent_id FROM simulation_events e JOIN simulation_turns t ON t.id=e.turn_id WHERE e.visibility='Place' AND e.kind!='ActivityChanged' ORDER BY e.sequence DESC LIMIT ?")
            .bind(limit.min(1000)).fetch_all(&mut *tx).await.map_err(storage)?;
        let mut events = Vec::new();
        for row in rows.into_iter().rev() {
            let payload: Value =
                serde_json::from_str(&row.get::<String, _>(3)).map_err(|_| Error::Storage)?;
            events.push(PublishedEvent {
                speaker_id: row.get(4),
                sequence: row.get(0),
                turn_number: row.get(1),
                kind: row.get(2),
                text: payload["text"].as_str().ok_or(Error::Storage)?.into(),
                speaker: payload["speaker"].as_str().map(str::to_owned),
            });
        }
        let rows = sqlx::query("SELECT id,text FROM (SELECT id,json_extract(payload,'$.value.text') text,accept_sequence ordering FROM pending_commands WHERE status='Accepted' AND target LIKE 'theme:%' AND json_extract(payload,'$.kind')='Theme' UNION ALL SELECT p.command_id,p.text,COALESCE(c.accept_sequence,p.sequence) FROM publication_pending p LEFT JOIN pending_commands c ON c.id=p.command_id WHERE p.kind='ThemeIntroduced') ORDER BY ordering DESC LIMIT ?")
            .bind(limit.min(1000)).fetch_all(&mut *tx).await.map_err(storage)?;
        let notices = rows
            .into_iter()
            .rev()
            .map(|r| ThemeNotice {
                id: r.get(0),
                text: r.get(1),
            })
            .collect();
        tx.commit().await.map_err(storage)?;
        Ok((events, notices))
    }
    /// P2/P3 finite recent experience; P4 replaces the cap with active memory ranges.
    pub async fn agent_experiences(
        &self,
        agent: &str,
        turns: u32,
    ) -> Result<Vec<Experience>, Error> {
        let rows = sqlx::query("WITH recent AS (SELECT t.id FROM experienced_turns x JOIN simulation_turns t ON t.id=x.turn_id WHERE x.agent_id=? ORDER BY t.number DESC LIMIT ?) SELECT e.visibility,e.kind,e.payload FROM agent_experiences x JOIN simulation_events e ON e.id=x.event_id JOIN recent r ON r.id=e.turn_id WHERE x.agent_id=? ORDER BY e.sequence")
            .bind(agent).bind(turns.min(100)).bind(agent).fetch_all(&self.pool).await.map_err(storage)?;
        rows.iter()
            .map(|r| {
                let payload: Value =
                    serde_json::from_str(&r.get::<String, _>(2)).map_err(|_| Error::Storage)?;
                match (
                    r.get::<String, _>(0).as_str(),
                    r.get::<String, _>(1).as_str(),
                ) {
                    (
                        "Place",
                        "ThemeIntroduced" | "AgentJoined" | "AgentLeft" | "UtterancePublished"
                        | "SilenceRecorded" | "ActivityChanged",
                    ) => {
                        let text = payload["text"].as_str().ok_or(Error::Storage)?;
                        Ok(Experience::Public(
                            if let Some(speaker) = payload["speaker"].as_str() {
                                format!("{speaker}: {text}")
                            } else {
                                text.into()
                            },
                        ))
                    }
                    ("Self", "SpeakingIntentDeclared") => Ok(Experience::OwnDecision(Decision {
                        current_activity: payload["currentActivity"].as_str().map(str::to_owned),
                        wants: payload["wantsToSpeak"].as_bool().ok_or(Error::Storage)?,
                        desire: payload["speakingDesire"]
                            .as_u64()
                            .and_then(|n| u8::try_from(n).ok())
                            .ok_or(Error::Storage)?,
                        reason: payload["reason"].as_str().ok_or(Error::Storage)?.into(),
                    })),
                    ("Self", "SpeakingRightGranted" | "SpeakingRightDenied") => {
                        Ok(Experience::OwnLottery {
                            won: payload["won"].as_bool().ok_or(Error::Storage)?,
                        })
                    }
                    _ => Err(Error::Storage),
                }
            })
            .collect()
    }
}
pub(crate) async fn apply_member(
    tx: &mut Transaction<'_, Sqlite>,
    command: &str,
    agent: &str,
    present: bool,
    revision: i64,
    next: i64,
) -> Result<(), Error> {
    AgentId::parse(agent)?;
    if revision < 0 || command.is_empty() {
        return Err(Error::InvalidInput);
    }
    let fingerprint =
        encoded(&json!({"agent":agent,"present":present,"revision":revision,"next":next}))?;
    if receipt_exists(tx, command, &fingerprint).await? {
        return Ok(());
    }
    no_active_turn(tx).await?;
    let row: Option<(bool, i64)> =
        sqlx::query_as("SELECT present,revision FROM memberships WHERE agent_id=?")
            .bind(agent)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    if row.map(|r| r.1).unwrap_or(0) != revision {
        return Err(Error::Conflict);
    }
    let name: String =
        sqlx::query_scalar("SELECT json_extract(data,'$.name') FROM agents WHERE id=?")
            .bind(agent)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?
            .ok_or(Error::InvalidInput)?;
    if next <= revision {
        return Err(Error::Conflict);
    }
    sqlx::query("INSERT INTO memberships VALUES(?,?,?) ON CONFLICT(agent_id) DO UPDATE SET present=excluded.present,revision=excluded.revision")
            .bind(agent).bind(present).bind(next).execute(&mut **tx).await.map_err(storage)?;
    if present {
        sqlx::query(
            "INSERT INTO budget_accounts VALUES(?,100,100,0,0,1) ON CONFLICT(id) DO NOTHING",
        )
        .bind(format!("mock:{agent}"))
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    }
    save_receipt(tx, command, &fingerprint).await?;
    if row.map(|r| r.0).unwrap_or(false) != present {
        sqlx::query("INSERT INTO publication_pending(command_id,kind,text,subject_agent_id) VALUES(?,?,?,?)")
                .bind(command).bind(if present {"AgentJoined"} else {"AgentLeft"}).bind(name).bind(agent).execute(&mut **tx).await.map_err(storage)?;
    }
    Ok(())
}
pub(crate) async fn apply_theme(
    tx: &mut Transaction<'_, Sqlite>,
    command: &str,
    text: &str,
) -> Result<(), Error> {
    let text = text.trim();
    if command.is_empty() || text.is_empty() || text.chars().count() > 4000 || text.len() > 16384 {
        return Err(Error::InvalidInput);
    }
    let fingerprint = encoded(&json!({"theme":text}))?;
    if receipt_exists(tx, command, &fingerprint).await? {
        return Ok(());
    }
    // Themes enter the publication queue even while no turn can run.
    save_receipt(tx, command, &fingerprint).await?;
    sqlx::query(
        "INSERT INTO publication_pending(command_id,kind,text) VALUES(?,'ThemeIntroduced',?)",
    )
    .bind(command)
    .bind(text)
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(())
}

async fn no_active_turn(tx: &mut Transaction<'_, Sqlite>) -> Result<(), Error> {
    let active: i64 =
        sqlx::query_scalar("SELECT count(*) FROM simulation_turns WHERE outcome IS NULL")
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    if active == 0 {
        Ok(())
    } else {
        Err(Error::Conflict)
    }
}
pub(crate) async fn receipt_exists(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    fingerprint: &str,
) -> Result<bool, Error> {
    let existing: Option<String> =
        sqlx::query_scalar("SELECT fingerprint FROM management_receipts WHERE id=?")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    match existing {
        Some(old) if old == fingerprint => Ok(true),
        Some(_) => Err(Error::Conflict),
        None => Ok(false),
    }
}
pub(crate) async fn save_receipt(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    fingerprint: &str,
) -> Result<(), Error> {
    sqlx::query("INSERT INTO management_receipts VALUES(?,?)")
        .bind(id)
        .bind(fingerprint)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}
#[allow(clippy::too_many_arguments)]
async fn append_event(
    tx: &mut Transaction<'_, Sqlite>,
    turn: &str,
    subject: Option<&str>,
    visibility: &str,
    kind: &str,
    payload: Value,
    recipients: &[String],
) -> Result<(), Error> {
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,?,?,?,?,?)")
        .bind(&id).bind(turn).bind(subject).bind(visibility).bind(kind).bind(encoded(&payload)?).execute(&mut **tx).await.map_err(storage)?;
    for recipient in recipients {
        sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
            .bind(recipient)
            .bind(&id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mederium_engine::turn::AgentInput;

    #[tokio::test]
    async fn suspend_while_waiting_for_sqlite_drops_the_unpublished_proposal() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let s = SqliteStore::memory().await.unwrap();
        s.load_samples().await.unwrap();
        let a = s.catalog().await.unwrap().agents.remove(0);
        s.set_member("join", &a.id, true, 0).await.unwrap();
        s.save_lifecycle(Lifecycle::Running, true).await.unwrap();
        let plan = TurnSnapshot {
            world: "world".into(),
            place: "place".into(),
            agents: vec![AgentInput {
                current_activity: None,
                id: a.id.clone(),
                name: a.name,
                soul: a.markdown,
                energy: 100,
                can_decide: true,
                can_speak: true,
                experiences: vec![],
            }],
        };
        s.begin_simulation_turn("turn", &plan).await.unwrap();
        let mut machine = TurnMachine::new(plan, &[0]).unwrap();
        machine
            .record_decision(
                &a.id,
                Ok(Decision {
                    current_activity: None,
                    wants: true,
                    desire: 100,
                    reason: "話したい".into(),
                }),
                99,
                true,
            )
            .unwrap();
        machine.arbitrate(0).unwrap();
        machine.take_utterance().unwrap();
        machine
            .finish_utterance(Ok("unpublished-before-sleep".into()))
            .unwrap();
        let current = AtomicBool::new(true);
        let blocker = s.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let pending = s.commit_simulation_turn_checked("turn", &mut machine, || {
            current.load(Ordering::SeqCst)
        });
        tokio::pin!(pending);
        tokio::select! {
            result = &mut pending => panic!("publication escaped the blocked transaction: {result:?}"),
            _ = tokio::time::sleep(std::time::Duration::from_millis(20)) => {}
        }
        current.store(false, Ordering::SeqCst);
        blocker.commit().await.unwrap();
        pending.await.unwrap();
        assert_eq!(
            s.turn_outcome("turn").await.unwrap(),
            Some("interrupted".into())
        );
        let timeline = s.simulation_timeline(100).await.unwrap();
        assert!(!timeline
            .iter()
            .any(|e| matches!(e.kind.as_str(), "UtterancePublished" | "SilenceRecorded")));
        // The already published join and the owner's known decision survive.
        assert!(timeline.iter().any(|e| e.kind == "AgentJoined"));
        assert!(s
            .agent_experiences(&a.id, 100)
            .await
            .unwrap()
            .iter()
            .any(|e| matches!(e, Experience::OwnDecision(_))));
    }

    #[tokio::test]
    async fn failure_at_publication_rolls_back_private_events_experiences_and_terminal_state() {
        let s = SqliteStore::memory().await.unwrap();
        s.load_samples().await.unwrap();
        let a = s.catalog().await.unwrap().agents.remove(0);
        s.set_member("join", &a.id, true, 0).await.unwrap();
        s.save_lifecycle(Lifecycle::Running, true).await.unwrap();
        let plan = TurnSnapshot {
            world: "world".into(),
            place: "place".into(),
            agents: vec![AgentInput {
                current_activity: None,
                id: a.id.clone(),
                name: a.name,
                soul: a.markdown,
                energy: 100,
                can_decide: true,
                can_speak: true,
                experiences: vec![],
            }],
        };
        s.begin_simulation_turn("turn", &plan).await.unwrap();
        let previous = s.agent_experiences(&a.id, 100).await.unwrap();
        let mut machine = TurnMachine::new(plan, &[0]).unwrap();
        machine
            .record_decision(
                &a.id,
                Ok(Decision {
                    current_activity: None,
                    wants: false,
                    desire: 0,
                    reason: "聞いていたい".into(),
                }),
                99,
                true,
            )
            .unwrap();
        machine.arbitrate(0).unwrap();
        sqlx::raw_sql("CREATE TRIGGER fail_publication BEFORE INSERT ON simulation_events WHEN NEW.kind='SilenceRecorded' BEGIN SELECT RAISE(ABORT,'injected'); END;").execute(&s.pool).await.unwrap();
        assert_eq!(
            s.commit_simulation_turn("turn", &machine).await,
            Err(Error::Storage)
        );
        assert_eq!(s.turn_outcome("turn").await.unwrap(), None);
        assert_eq!(s.agent_experiences(&a.id, 100).await.unwrap(), previous);
        sqlx::raw_sql("DROP TRIGGER fail_publication")
            .execute(&s.pool)
            .await
            .unwrap();
        s.commit_simulation_turn("turn", &machine).await.unwrap();
        assert_eq!(s.turn_outcome("turn").await.unwrap(), Some("silent".into()));
    }
}
