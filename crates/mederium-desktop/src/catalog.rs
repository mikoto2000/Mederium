use crate::storage::SqliteStore;
use mederium_domain::{configuration::*, Error};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sqlx::{Row, Sqlite, Transaction};

pub(crate) async fn ensure_profile_not_retired(
    tx: &mut Transaction<'_, Sqlite>,
    profile: &str,
) -> Result<(), Error> {
    let retired: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM retired_model_profiles WHERE profile_id=?)",
    )
    .bind(profile)
    .fetch_one(&mut **tx)
    .await
    .map_err(|_| Error::Storage)?;
    if retired {
        Err(Error::Conflict)
    } else {
        Ok(())
    }
}

/// Shared catalog identity check, independent of any pricing contract.
pub(crate) async fn profile_in(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> Result<ProfileDto, Error> {
    let row = sqlx::query("SELECT data,revision FROM active_model_profiles WHERE id=?")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|_| Error::Storage)?
        .ok_or(Error::ModelContractChanged)?;
    let profile: ProfileDto =
        serde_json::from_str(&row.get::<String, _>(0)).map_err(|_| Error::Storage)?;
    if profile.revision != row.get::<i64, _>(1) || profile.id != id {
        return Err(Error::Storage);
    }
    Ok(profile)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorldDto {
    pub id: String,
    pub name: String,
    pub markdown: String,
    pub revision: i64,
    pub interval_seconds: u32,
    pub short_memory_capacity: u32,
    pub long_memory_capacity: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlaceDto {
    pub id: String,
    pub world_id: String,
    pub name: String,
    pub markdown: String,
    pub revision: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentDto {
    #[serde(default)]
    pub icon_data_url: Option<String>,
    pub id: String,
    pub world_id: String,
    pub name: String,
    pub markdown: String,
    pub revision: i64,
    pub model_profile_id: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectionDto {
    pub id: String,
    pub name: String,
    pub url: String,
    pub auth_mode: String,
    pub revision: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileDto {
    pub id: String,
    pub connection_id: String,
    pub model_id: String,
    pub context_limit: u32,
    pub max_output: u32,
    #[serde(
        default = "count_towards_world_budget_by_default",
        skip_serializing_if = "is_true"
    )]
    pub count_towards_world_budget: bool,
    pub verification: String,
    pub source: String,
    pub confirmed_at: String,
    pub revision: i64,
}
pub(crate) fn count_towards_world_budget_by_default() -> bool {
    true
}
pub(crate) fn is_true(value: &bool) -> bool {
    *value
}
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub world: Option<WorldDto>,
    pub place: Option<PlaceDto>,
    pub agents: Vec<AgentDto>,
    pub connections: Vec<ConnectionDto>,
    pub profiles: Vec<ProfileDto>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SampleDefinition {
    pub name: String,
    pub markdown: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SampleDraft {
    pub world: SampleDefinition,
    pub place: SampleDefinition,
    pub agents: [SampleDefinition; 3],
}
pub fn sample_draft() -> SampleDraft {
    let definition = |name: &str, markdown: &str| SampleDefinition {
        name: name.into(),
        markdown: markdown.into(),
    };
    SampleDraft {
        world: definition(
            "いつもの日常",
            include_str!("../../../examples/worlds/default/WORLD.md"),
        ),
        place: definition(
            "ラウンジ",
            include_str!("../../../examples/worlds/default/places/lounge/PLACE.md"),
        ),
        agents: [
            definition(
                "アリス",
                include_str!("../../../examples/agents/alice/SOUL.md"),
            ),
            definition(
                "ルナ",
                include_str!("../../../examples/agents/luna/SOUL.md"),
            ),
            definition(
                "シオン",
                include_str!("../../../examples/agents/shion/SOUL.md"),
            ),
        ],
    }
}

impl SqliteStore {
    pub async fn catalog(&self) -> Result<Catalog, Error> {
        crate::profile::measure(
            crate::profile::Operation::SqliteRead,
            crate::profile::Ids::default(),
            async {
                let mut tx = self.pool.begin().await.map_err(|_| Error::Storage)?;
                let result = Catalog {
                    world: read_rows::<WorldDto>(&mut tx, "SELECT data FROM worlds")
                        .await?
                        .pop(),
                    place: read_rows::<PlaceDto>(&mut tx, "SELECT data FROM places")
                        .await?
                        .pop(),
                    agents: read_rows(&mut tx, "SELECT data FROM agents ORDER BY id").await?,
                    connections: read_rows(&mut tx, "SELECT data FROM connections ORDER BY id")
                        .await?,
                    profiles: read_rows(
                        &mut tx,
                        "SELECT data FROM active_model_profiles ORDER BY id",
                    )
                    .await?,
                };
                tx.commit().await.map_err(|_| Error::Storage)?;
                Ok(result)
            },
        )
        .await
    }
    pub async fn load_samples(&self) -> Result<(), Error> {
        self.register_samples(sample_draft()).await
    }
    pub async fn register_samples(&self, draft: SampleDraft) -> Result<(), Error> {
        for item in [&draft.world, &draft.place]
            .into_iter()
            .chain(draft.agents.iter())
        {
            definition(&item.name, &item.markdown, 0).validate()?;
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(|_| Error::Storage)?;
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM worlds")
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| Error::Storage)?;
        if count != 0 {
            return Err(Error::Conflict);
        }
        let world_id = "11111111-1111-4111-8111-111111111111";
        write_record(
            &mut tx,
            Table::World,
            &WorldDto {
                id: world_id.into(),
                name: draft.world.name,
                markdown: draft.world.markdown,
                revision: 0,
                interval_seconds: 180,
                short_memory_capacity: 12000,
                long_memory_capacity: 6000,
            },
        )
        .await?;
        write_record(
            &mut tx,
            Table::Place,
            &PlaceDto {
                id: "22222222-2222-4222-8222-222222222222".into(),
                world_id: world_id.into(),
                name: draft.place.name,
                markdown: draft.place.markdown,
                revision: 0,
            },
        )
        .await?;
        for (id, definition) in [
            "33333333-3333-4333-8333-333333333333",
            "44444444-4444-4444-8444-444444444444",
            "55555555-5555-4555-8555-555555555555",
        ]
        .into_iter()
        .zip(draft.agents)
        {
            write_record(
                &mut tx,
                Table::Agent,
                &AgentDto {
                    icon_data_url: None,
                    id: id.into(),
                    world_id: world_id.into(),
                    name: definition.name,
                    markdown: definition.markdown,
                    revision: 0,
                    model_profile_id: None,
                },
            )
            .await?;
        }
        tx.commit().await.map_err(|_| Error::Storage)
    }
    pub async fn save_world_dto(&self, value: WorldDto) -> Result<(), Error> {
        let value = normalize_world(value)?;
        self.save_record(Table::World, &value).await
    }
    pub async fn save_place_dto(&self, value: PlaceDto) -> Result<(), Error> {
        let value = normalize_place(value)?;
        self.save_record(Table::Place, &value).await
    }
    pub async fn save_agent_dto(&self, value: AgentDto) -> Result<(), Error> {
        let value = normalize_agent(value)?;
        self.save_record(Table::Agent, &value).await
    }
    pub async fn save_connection(&self, value: ConnectionDto) -> Result<(), Error> {
        let value = normalize_connection(value)?;
        self.save_record(Table::Connection, &value).await
    }
    pub async fn save_profile(&self, value: ProfileDto) -> Result<(), Error> {
        let value = normalize_profile(value)?;
        self.save_record(Table::Profile, &value).await
    }
    async fn save_record<T: Serialize>(&self, table: Table, value: &T) -> Result<(), Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(|_| Error::Storage)?;
        write_record(&mut tx, table, value).await?;
        tx.commit().await.map_err(|_| Error::Storage)
    }
}

pub(crate) fn normalize_world(mut value: WorldDto) -> Result<WorldDto, Error> {
    value.id = identifier(&value.id)?;
    let world = World {
        id: WorldId::parse(&value.id)?,
        definition: definition(&value.name, &value.markdown, value.revision),
        interval_seconds: value.interval_seconds,
        short_memory_capacity: value.short_memory_capacity,
        long_memory_capacity: value.long_memory_capacity,
    };
    world.validate()?;
    Ok(value)
}

pub(crate) fn normalize_place(mut value: PlaceDto) -> Result<PlaceDto, Error> {
    value.id = identifier(&value.id)?;
    let place = Place {
        id: PlaceId::parse(&value.id)?,
        world_id: WorldId::parse(&value.world_id)?,
        definition: definition(&value.name, &value.markdown, value.revision),
    };
    place.definition.validate()?;
    Ok(value)
}

pub(crate) fn normalize_agent(mut value: AgentDto) -> Result<AgentDto, Error> {
    value.icon_data_url = crate::avatar::normalize(value.icon_data_url)?;
    value.id = identifier(&value.id)?;
    let agent = Agent {
        id: AgentId::parse(&value.id)?,
        world_id: WorldId::parse(&value.world_id)?,
        definition: definition(&value.name, &value.markdown, value.revision),
        model_profile_id: value
            .model_profile_id
            .as_deref()
            .map(ModelProfileId::parse)
            .transpose()?,
    };
    agent.definition.validate()?;
    Ok(value)
}

pub(crate) fn normalize_connection(mut value: ConnectionDto) -> Result<ConnectionDto, Error> {
    value.id = identifier(&value.id)?;
    ConnectionId::parse(&value.id)?;
    definition(&value.name, "", value.revision).validate()?;
    let url = url::Url::parse(&value.url).map_err(|_| Error::InvalidInput)?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !matches!(value.auth_mode.as_str(), "none" | "bearer")
    {
        return Err(Error::InvalidInput);
    }
    value.url = url.to_string().trim_end_matches('/').into();
    Ok(value)
}

pub(crate) fn normalize_profile(mut value: ProfileDto) -> Result<ProfileDto, Error> {
    value.id = identifier(&value.id)?;
    ModelProfileId::parse(&value.id)?;
    ConnectionId::parse(&value.connection_id)?;
    if value.model_id.trim().is_empty()
        || value.model_id.len() > 200
        || value.context_limit == 0
        || value.max_output == 0
        || value.max_output >= value.context_limit
        || value.source.len() > 1000
        || value.confirmed_at.len() > 40
        || !matches!(
            value.verification.as_str(),
            "Manual" | "Unknown" | "DocVerified"
        )
    {
        return Err(Error::InvalidInput);
    }
    Ok(value)
}

fn identifier(value: &str) -> Result<String, Error> {
    let result = if value.is_empty() {
        uuid::Uuid::new_v4().to_string()
    } else {
        value.into()
    };
    AgentId::parse(&result)?;
    Ok(result)
}
fn definition(name: &str, markdown: &str, revision: i64) -> Definition {
    Definition {
        name: name.into(),
        markdown: markdown.into(),
        revision,
    }
}
async fn read_rows<T: DeserializeOwned>(
    tx: &mut Transaction<'_, Sqlite>,
    query: &'static str,
) -> Result<Vec<T>, Error> {
    let rows: Vec<String> = sqlx::query_scalar(query)
        .fetch_all(&mut **tx)
        .await
        .map_err(|_| Error::Storage)?;
    rows.into_iter()
        .map(|s| serde_json::from_str(&s).map_err(|_| Error::Storage))
        .collect()
}
#[derive(Clone, Copy)]
pub(crate) enum Table {
    World,
    Place,
    Agent,
    Connection,
    Profile,
}
pub(crate) async fn write_record<T: Serialize>(
    tx: &mut Transaction<'_, Sqlite>,
    table: Table,
    value: &T,
) -> Result<(), Error> {
    let json = serde_json::to_value(value).map_err(|_| Error::InvalidInput)?;
    let revision = json["revision"].as_i64().ok_or(Error::InvalidInput)?;
    let id = json["id"].as_str().ok_or(Error::InvalidInput)?;
    if json["revision"].as_i64() == Some(0) {
        let kind = match table {
            Table::World => Some("world"),
            Table::Agent => Some("agent"),
            _ => None,
        };
        if let Some(kind) = kind {
            let pending: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pending_commands WHERE target=? AND status='Accepted')",
            ).bind(format!("{kind}:{id}")).fetch_one(&mut **tx).await.map_err(|_| Error::Storage)?;
            if pending {
                return Err(Error::Conflict);
            }
        }
    }
    write_record_at(
        tx,
        table,
        value,
        revision.checked_add(1).ok_or(Error::Overflow)?,
    )
    .await
}
pub(crate) async fn write_record_at<T: Serialize>(
    tx: &mut Transaction<'_, Sqlite>,
    table: Table,
    value: &T,
    next: i64,
) -> Result<(), Error> {
    let json = serde_json::to_value(value).map_err(|_| Error::InvalidInput)?;
    write_catalog_record(tx, table, json, next).await
}

pub(crate) async fn write_catalog_record(
    tx: &mut Transaction<'_, Sqlite>,
    table: Table,
    mut json: serde_json::Value,
    next: i64,
) -> Result<(), Error> {
    let id = json["id"].as_str().ok_or(Error::InvalidInput)?.to_owned();
    let revision = json["revision"].as_i64().ok_or(Error::InvalidInput)?;
    if revision < 0 {
        return Err(Error::InvalidInput);
    }
    if next <= revision {
        return Err(Error::Conflict);
    }
    json["revision"] = next.into();
    let data = serde_json::to_string(&json).map_err(|_| Error::InvalidInput)?;
    let world = json["worldId"].as_str().unwrap_or("");
    let profile = json["modelProfileId"].as_str();
    let connection = json["connectionId"].as_str().unwrap_or("");
    match table {
        Table::Profile => ensure_profile_not_retired(tx, &id).await?,
        Table::Agent => {
            if let Some(id) = profile {
                ensure_profile_not_retired(tx, id).await?;
            }
        }
        _ => {}
    }
    let result=if revision==0 {
        match table {
            Table::World=>sqlx::query("INSERT INTO worlds(id,revision,singleton,data) VALUES(?,?,1,?)").bind(&id).bind(next).bind(&data).execute(&mut **tx).await,
            Table::Place=>sqlx::query("INSERT INTO places VALUES(?,?,?,?)").bind(&id).bind(next).bind(world).bind(&data).execute(&mut **tx).await,
            Table::Agent=>sqlx::query("INSERT INTO agents VALUES(?,?,?,?,?)").bind(&id).bind(next).bind(world).bind(profile).bind(&data).execute(&mut **tx).await,
            Table::Connection=>sqlx::query("INSERT INTO connections VALUES(?,?,?)").bind(&id).bind(next).bind(&data).execute(&mut **tx).await,
            Table::Profile=>sqlx::query("INSERT INTO model_profiles VALUES(?,?,?,?)").bind(&id).bind(next).bind(connection).bind(&data).execute(&mut **tx).await,
        }
    } else {
        match table {
            Table::World=>sqlx::query("UPDATE worlds SET revision=?,data=? WHERE id=? AND revision=?").bind(next).bind(&data).bind(&id).bind(revision).execute(&mut **tx).await,
            Table::Place=>sqlx::query("UPDATE places SET revision=?,data=? WHERE id=? AND revision=? AND world_id=?").bind(next).bind(&data).bind(&id).bind(revision).bind(world).execute(&mut **tx).await,
            Table::Agent=>sqlx::query("UPDATE agents SET revision=?,data=?,model_profile_id=? WHERE id=? AND revision=? AND world_id=?").bind(next).bind(&data).bind(profile).bind(&id).bind(revision).bind(world).execute(&mut **tx).await,
            Table::Connection=>sqlx::query("UPDATE connections SET revision=?,data=? WHERE id=? AND revision=?").bind(next).bind(&data).bind(&id).bind(revision).execute(&mut **tx).await,
            Table::Profile=>sqlx::query("UPDATE model_profiles SET revision=?,data=? WHERE id=? AND revision=? AND connection_id=?").bind(next).bind(&data).bind(&id).bind(revision).bind(connection).execute(&mut **tx).await,
        }
    }.map_err(|e|if e.as_database_error().is_some_and(|e|e.is_unique_violation() || e.is_foreign_key_violation()) {Error::Conflict}else{Error::Storage})?;
    if result.rows_affected() != 1 {
        return Err(Error::Conflict);
    }
    Ok(())
}

impl mederium_engine::ConfigurationStore for SqliteStore {
    async fn save_world(&self, w: &World) -> Result<(), Error> {
        self.save_record(
            Table::World,
            &WorldDto {
                id: w.id.as_str().into(),
                name: w.definition.name.clone(),
                markdown: w.definition.markdown.clone(),
                revision: w.definition.revision,
                interval_seconds: w.interval_seconds,
                short_memory_capacity: w.short_memory_capacity,
                long_memory_capacity: w.long_memory_capacity,
            },
        )
        .await
    }
    async fn save_place(&self, p: &Place) -> Result<(), Error> {
        self.save_record(
            Table::Place,
            &PlaceDto {
                id: p.id.as_str().into(),
                world_id: p.world_id.as_str().into(),
                name: p.definition.name.clone(),
                markdown: p.definition.markdown.clone(),
                revision: p.definition.revision,
            },
        )
        .await
    }
    async fn save_agent(&self, a: &Agent) -> Result<(), Error> {
        self.save_record(
            Table::Agent,
            &AgentDto {
                icon_data_url: sqlx::query_scalar::<_, Option<String>>(
                    "SELECT json_extract(data,'$.iconDataUrl') FROM agents WHERE id=?",
                )
                .bind(a.id.as_str())
                .fetch_optional(&self.pool)
                .await
                .map_err(|_| Error::Storage)?
                .flatten(),
                id: a.id.as_str().into(),
                world_id: a.world_id.as_str().into(),
                name: a.definition.name.clone(),
                markdown: a.definition.markdown.clone(),
                revision: a.definition.revision,
                model_profile_id: a.model_profile_id.as_ref().map(|id| id.as_str().into()),
            },
        )
        .await
    }
}

#[cfg(test)]
mod memory_capacity_world_tests {
    use super::*;

    #[test]
    fn memory_capacity_world_config_validates_both_bounds() {
        let mut world: WorldDto = serde_json::from_value(serde_json::json!({
            "id":"11111111-1111-4111-8111-111111111111",
            "name":"world","markdown":"","revision":0,"intervalSeconds":180,
            "shortMemoryCapacity":12000,"longMemoryCapacity":6000
        }))
        .unwrap();
        assert!(normalize_world(world.clone()).is_ok());
        world.short_memory_capacity = 32001;
        assert!(normalize_world(world.clone()).is_err());
        world.short_memory_capacity = 1;
        world.long_memory_capacity = 12001;
        assert!(normalize_world(world).is_err());
    }
}
