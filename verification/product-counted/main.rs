//! Explicit provider proof; never the normal product executable.

use serde::Deserialize;
use std::{io::Read, path::PathBuf};
const ENDPOINT: &str = "https://api.openai.com/v1";
const MODEL: &str = "gpt-5.4-mini-2026-03-17";
const MAX_MONEY: i64 = 2_000_000; // USD 0.002, not four times this amount.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    authorized: bool,
    approval_id: String,
    endpoint: String,
    model: String,
    max_http_requests: u32,
    max_generations: u32,
    max_output_tokens: u32,
    max_money_nano_usd: i64,
    starts_at_ms: i64,
    expires_at_ms: i64,
    standard_nonregional_pricing: bool,
    evidence_directory: PathBuf,
}
impl Approval {
    fn validate(&self, now: i64) -> Result<(), &'static str> {
        if !self.authorized
            || uuid::Uuid::parse_str(&self.approval_id).is_err()
            || self.endpoint != ENDPOINT
            || self.model != MODEL
            || self.max_http_requests != 2
            || self.max_generations != 1
            || self.max_output_tokens != 128
            || self.max_money_nano_usd != MAX_MONEY
            || !self.standard_nonregional_pricing
            || !self.evidence_directory.is_absolute()
            || self.evidence_directory.exists()
            || self.starts_at_ms > now
            || self.expires_at_ms <= now
            || self
                .expires_at_ms
                .checked_sub(self.starts_at_ms)
                .is_none_or(|v| !(1..=1_800_000).contains(&v))
        {
            return Err("Fresh approval, new directory and exact finite limits required");
        }
        Ok(())
    }
}
fn now_ms() -> Result<i64, &'static str> {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "Clock unavailable")?;
    i64::try_from(elapsed.as_millis()).map_err(|_| "Clock overflow")
}
fn read_approval() -> Result<Approval, &'static str> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 || args[0] != "--authorized-trial" {
        return Err("Explicit authorized-trial manifest required");
    }
    let file = std::fs::File::open(&args[1]).map_err(|_| "Approval file unavailable")?;
    let mut bytes = Vec::new();
    file.take(16_385)
        .read_to_end(&mut bytes)
        .map_err(|_| "Approval file unreadable")?;
    if bytes.len() > 16_384 {
        return Err("Approval file too large");
    }
    let approval: Approval = serde_json::from_slice(&bytes).map_err(|_| "Approval file invalid")?;
    approval.validate(now_ms()?)?;
    Ok(approval)
}
fn main() {
    let result = read_approval().and_then(|approval| {
        #[cfg(all(windows, target_arch = "x86_64"))]
        {
            native::run(approval)
        }
        #[cfg(not(all(windows, target_arch = "x86_64")))]
        {
            let _ = approval;
            Err("Verified Windows x64 configuration required")
        }
    });
    if let Err(code) = result {
        eprintln!("{code}");
        std::process::exit(1);
    }
}
#[cfg(all(windows, target_arch = "x86_64"))]
mod native {
    use super::*;
    use mederium_desktop::{
        budget_amounts::parse_budget_amount,
        budget_definitions::BudgetDefinition,
        catalog::{ConnectionDto, ProfileDto},
        credential_commands::CredentialMutation,
        driver::Driver,
        model_contract::*,
        model_contract_storage::ModelContractSettingDto,
        process_lock::DatastoreLock,
        route_policy::PlaintextConsent,
        runtime::{SystemClock, SystemRandom},
        storage::SqliteStore,
    };
    use mederium_domain::{
        budget::{
            BudgetAccountSpec, BudgetOwnerKind, BudgetScope, BudgetUnit, ClockReading, RefillKind,
        },
        Error,
    };
    use std::{
        path::Path,
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc,
        },
        time::{Duration, Instant},
    };
    fn failure(_: Error) -> &'static str {
        "Native operation failed; retain recorded facts, no retry"
    }
    pub(super) async fn setup(
        store: &SqliteStore,
        approval: &Approval,
    ) -> Result<(String, String, String), &'static str> {
        let now = now_ms()? / 1000 * 1000;
        store.load_samples().await.map_err(failure)?;
        let catalog = store.catalog().await.map_err(failure)?;
        let world = catalog.world.ok_or("World unavailable")?.id;
        let connection = uuid::Uuid::new_v4().to_string();
        let profile = uuid::Uuid::new_v4().to_string();
        store
            .save_connection(ConnectionDto {
                id: connection.clone(),
                name: "限定OpenAI入力計数試験（終了後キー削除）".into(),
                url: ENDPOINT.into(),
                auth_mode: "bearer".into(),
                revision: 0,
            })
            .await
            .map_err(failure)?;
        store
            .save_profile(ProfileDto {
                id: profile.clone(),
                connection_id: connection.clone(),
                model_id: MODEL.into(),
                context_limit: 1152,
                max_output: 128,
                billing_class: "Paid".into(),
                verification: "Manual".into(),
                source: "https://developers.openai.com/api/docs/models/gpt-5.4-mini".into(),
                confirmed_at: jiff::Timestamp::from_millisecond(now)
                    .map_err(|_| "Time invalid")?
                    .to_string(),
                revision: 0,
            })
            .await
            .map_err(failure)?;
        let evidence=EvidenceDto { source:"OpenAI official GPT-5.4 mini pricing: text Standard; no regional uplift/tools; separate input count API free".into(),confirmed_at_ms:now,expires_at_ms:approval.expires_at_ms };
        store
            .save_model_contract(
                &uuid::Uuid::new_v4().to_string(),
                &ModelContractSettingDto {
                    review: None,
                    id: profile.clone(),
                    revision: 0,
                    profile_revision: 1,
                    connection_revision: 1,
                    spec: ModelContractDto {
                        adapter: "OpenAIResponses".into(),
                        output_parameter: "max_output_tokens".into(),
                        capabilities: evidence.clone(),
                        estimation: InputEstimationDto {
                            policy: "OpenAIExactInputTokens".into(),
                            bytes_per_token: 0,
                            fixed_overhead_tokens: 0,
                            safety_margin_tokens: 0,
                            evidence: evidence.clone(),
                        },
                        pricing: PricingDto::Tokens {
                            input_per_million: "0.75".into(),
                            output_per_million: "4.5".into(),
                            cache: CachePricingDto::Discount {
                                money_per_million: "0.075".into(),
                            },
                            request_fee: "0".into(),
                            rounding: "PerBucketCeilingNanoUsd".into(),
                            all_charged_components_known: true,
                            evidence,
                        },
                    },
                },
                now,
            )
            .await
            .map_err(failure)?;
        for scope in [
            BudgetScope::AppDaily,
            BudgetScope::AppMonthly,
            BudgetScope::WorldDaily,
            BudgetScope::WorldMonthly,
            BudgetScope::Activity,
        ] {
            let app = matches!(scope, BudgetScope::AppDaily | BudgetScope::AppMonthly);
            let activity = scope == BudgetScope::Activity;
            store
                .create_budget_account(
                    &BudgetDefinition {
                        id: uuid::Uuid::new_v4().to_string(),
                        owner_kind: if activity {
                            BudgetOwnerKind::ConnectionTest
                        } else if app {
                            BudgetOwnerKind::App
                        } else {
                            BudgetOwnerKind::World
                        },
                        world_id: (!app).then(|| world.clone()),
                        agent_id: None,
                        timezone: "UTC".into(),
                        spec: BudgetAccountSpec {
                            scope,
                            unit: if activity {
                                BudgetUnit::Requests
                            } else {
                                BudgetUnit::MoneyNanoUsd
                            },
                            capacity: if activity { 2 } else { MAX_MONEY },
                            refill: if activity {
                                RefillKind::Manual
                            } else if matches!(
                                scope,
                                BudgetScope::AppDaily | BudgetScope::WorldDaily
                            ) {
                                RefillKind::Daily
                            } else {
                                RefillKind::Monthly
                            },
                        },
                    },
                    now,
                )
                .await
                .map_err(failure)?;
        }
        let mut calendar = store.budget_calendar_session().await.map_err(failure)?;
        store
            .observe_budget_calendar(
                &mut calendar,
                ClockReading {
                    utc_ms: now,
                    monotonic_ms: 0,
                },
            )
            .await
            .map_err(failure)?;
        Ok((world, connection, profile))
    }
    struct TrialFence {
        lifecycle: mederium_desktop::driver::LifecycleStamp,
        cancel: Arc<AtomicBool>,
        started: Instant,
        expires_at_ms: i64,
    }
    impl TrialFence {
        fn is_current(&self) -> bool {
            self.lifecycle.is_current()
                && !self.cancel.load(Ordering::Acquire)
                && self.started.elapsed() < Duration::from_secs(1800)
                && now_ms().is_ok_and(|time| time < self.expires_at_ms)
        }
    }
    async fn trial(
        driver: &Arc<Driver>,
        world: &str,
        connection: &str,
        profile: &str,
        approval: &Approval,
        fence: &TrialFence,
    ) -> Result<(), &'static str> {
        // No key reader or clipboard access: the user enters a key in the
        // ordinary set-only form. No request happens before that native store.
        loop {
            if !fence.is_current() {
                return Err("Trial cancelled or expired");
            }
            let snapshot = driver.snapshot().await.map_err(failure)?;
            if snapshot
                .credential_states
                .iter()
                .any(|c| c.connection_id == connection && c.metadata.state == "Stored")
            {
                let c = snapshot
                    .catalog
                    .connections
                    .iter()
                    .find(|c| c.id == connection)
                    .ok_or("Connection missing")?;
                let p = snapshot
                    .catalog
                    .profiles
                    .iter()
                    .find(|p| p.id == profile)
                    .ok_or("Profile missing")?;
                let contract = snapshot
                    .model_contracts
                    .iter()
                    .find(|c| c.id == profile)
                    .ok_or("Contract missing")?;
                if c.revision != 1
                    || c.url != ENDPOINT
                    || c.auth_mode != "bearer"
                    || p.revision != 1
                    || p.model_id != MODEL
                    || p.max_output != 128
                    || p.context_limit != 1152
                    || p.billing_class != "Paid"
                    || contract.revision != 1
                {
                    return Err("Trial configuration changed");
                }
                break;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        let route = driver
            .review_connection_route(connection, 1, None)
            .await
            .map_err(failure)?;
        driver
            .approve_connection_route(
                &uuid::Uuid::new_v4().to_string(),
                &route.review_id,
                PlaintextConsent::Denied,
            )
            .await
            .map_err(failure)?;
        // This is the only counter invocation. Failure returns, never retries.
        let quote = driver
            .review_counted_connection_test(&uuid::Uuid::new_v4().to_string(), world, profile)
            .await
            .map_err(failure)?;
        let money = parse_budget_amount(
            BudgetUnit::MoneyNanoUsd,
            quote
                .additional_money
                .as_deref()
                .ok_or("Protected quote required")?,
        )
        .map_err(failure)?;
        if !fence.is_current()
            || quote.url != ENDPOINT
            || quote.model_id != MODEL
            || quote.max_output != 128
            || quote.expires_at_ms > approval.expires_at_ms
            || money > MAX_MONEY
            || quote
                .counted_input_tokens
                .as_ref()
                .and_then(|n| n.parse::<i64>().ok())
                .is_none_or(|n| !(0..=1024).contains(&n))
        {
            return Err("Counted quote outside approved limits");
        }
        // Separate durable approval for a single new generation, conditional
        // on the exact quote falling inside the user's preapproved ceiling.
        let receipt = driver
            .approve_connection_test(&uuid::Uuid::new_v4().to_string(), &quote.review_id)
            .await
            .map_err(failure)?;
        if receipt.replayed || receipt.result != "Valid" {
            return Err("Provider result invalid; no retry");
        }
        Ok(())
    }
    async fn cleanup(directory: &Path, connection: &str) -> Result<bool, &'static str> {
        let store = SqliteStore::open(&directory.join("trial.db"))
            .await
            .map_err(failure)?;
        let state = store.credential_state(connection).await.map_err(failure)?;
        if state.state == "Empty" && !state.cleanup_pending {
            return Ok(true);
        }
        let catalog = store.catalog().await.map_err(failure)?;
        let revision = catalog
            .connections
            .iter()
            .find(|c| c.id == connection)
            .ok_or("Cleanup target missing")?
            .revision;
        let receipt = store
            .remove_credential(&CredentialMutation {
                command_id: uuid::Uuid::new_v4().to_string(),
                connection_id: connection.into(),
                connection_revision: revision,
                credential_revision: state.revision,
            })
            .await
            .map_err(failure)?;
        Ok(!receipt.cleanup_pending
            && store
                .credential_state(connection)
                .await
                .map_err(failure)?
                .state
                == "Empty")
    }
    pub(super) fn run(approval: Approval) -> Result<(), &'static str> {
        approval.validate(now_ms()?)?;
        let directory = approval.evidence_directory.clone();
        std::fs::create_dir(&directory).map_err(|_| "New trial directory required")?;
        let lock = DatastoreLock::acquire(&directory).map_err(|_| "Trial lock unavailable")?;
        let (driver, world, connection, profile) = tauri::async_runtime::block_on(async {
            let store = SqliteStore::open(&directory.join("trial.db"))
                .await
                .map_err(failure)?;
            let (world, connection, profile) = setup(&store, &approval).await?;
            let driver = Arc::new(
                Driver::with_datastore_lock(
                    store,
                    Box::<SystemClock>::default(),
                    Box::new(SystemRandom),
                    lock,
                )
                .await
                .map_err(failure)?,
            );
            Ok::<_, &'static str>((driver, world, connection, profile))
        })?;
        let browser = Arc::new(AtomicBool::new(false));
        let cancel = Arc::new(AtomicBool::new(false));
        let started = Instant::now();
        let setup_driver = driver.clone();
        mederium_desktop::secret_verification_builder(driver,browser.clone()).setup(move|app| {
            let fence=TrialFence {lifecycle:setup_driver.lifecycle_stamp(),cancel:cancel.clone(),started,expires_at_ms:approval.expires_at_ms};
            let window=tauri::WebviewWindowBuilder::new(app,"main",tauri::WebviewUrl::App("index.html".into()))
                .title("Mederium 限定試験 · OSキー保管で計数1＋生成1開始 · 上限0.002 USD")
                .inner_size(1180.0,800.0).data_directory(directory.join("browser")).devtools(false).build()?;
            // Same owned-window power invalidation and browser readback as G1/G2.
            let hwnd=window.hwnd()?;
            unsafe { mederium_desktop::power::install(hwnd.0.cast(),setup_driver.clone()) }.map_err(|_| "Power adapter unavailable")?;
            mederium_desktop::configure_secret_verification_webview(&window,browser).map_err(|_| "Browser storage settings unavailable")?;
            let closing_driver=setup_driver.clone();
            let closing_cancel=cancel.clone();
            window.on_window_event(move|event| {
                if let tauri::WindowEvent::CloseRequested {api,..}=event {
                    api.prevent_close(); closing_cancel.store(true,Ordering::Release); closing_driver.request_shutdown();
                }
            });
            let handle=app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let deadline_driver=setup_driver.clone();
                let deadline_cancel=cancel.clone();
                let remaining=approval.expires_at_ms.saturating_sub(now_ms().unwrap_or(i64::MAX)).max(0) as u64;
                let deadline=tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(remaining.min(1_800_000))).await;
                    deadline_cancel.store(true,Ordering::Release); deadline_driver.request_shutdown();
                });
                let result=trial(&setup_driver,&world,&connection,&profile,&approval,&fence).await;
                setup_driver.request_shutdown(); setup_driver.wait_idle().await;
                let _=setup_driver.snapshot().await; // Persist stopped power boundary before key cleanup.
                let clean=cleanup(&directory,&connection).await.unwrap_or(false);
                let records=match SqliteStore::open(&directory.join("trial.db")).await {
                    Ok(store)=>store.accounting_executions().await.ok(), Err(_)=>None,
                };
                let valid_records=records.as_ref().is_some_and(|rows| rows.len()==2 && rows.iter().all(|r|r.result_status=="Valid" && r.accounts.iter().all(|a| !matches!(a.state.as_str(),"Held"|"Unknown"))));
                let passed=result.is_ok() && clean && valid_records;
                let report=serde_json::json!({"passed":passed,"approvalId":approval.approval_id,"endpoint":ENDPOINT,"model":MODEL,"maxHttpRequests":2,"maxGenerations":1,"maxOutputTokens":128,"maxMoneyNanoUsd":MAX_MONEY,"failure":result.err(),"credentialCleanupConfirmed":clean,"connectionId":connection,"executions":records});
                let written=serde_json::to_vec_pretty(&report).ok().is_some_and(|bytes|std::fs::write(directory.join("result.json"),bytes).is_ok());
                deadline.abort(); handle.exit(if passed && written {0}else{1});
            });
            Ok(())
        }).run(mederium_desktop::secret_verification_context()).map_err(|_| "Trial window failed")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(all(windows, target_arch = "x86_64"))]
    #[tokio::test]
    async fn fixture_uses_five_finite_scopes_and_an_exact_count_fee_ceiling_without_io() {
        let time = now_ms().unwrap();
        let approval:Approval=serde_json::from_value(serde_json::json!({"authorized":true,"approval_id":uuid::Uuid::new_v4().to_string(),"endpoint":ENDPOINT,"model":MODEL,"max_http_requests":2,"max_generations":1,"max_output_tokens":128,"max_money_nano_usd":MAX_MONEY,"starts_at_ms":time,"expires_at_ms":time+1_800_000,"standard_nonregional_pricing":true,"evidence_directory":std::env::temp_dir().join(uuid::Uuid::new_v4().to_string())})).unwrap();
        let store = mederium_desktop::storage::SqliteStore::memory()
            .await
            .unwrap();
        let (_, _, profile) = native::setup(&store, &approval).await.unwrap();
        let overview = store.budget_overview().await.unwrap();
        assert_eq!(overview.accounts.len(), 5);
        assert_eq!(
            overview
                .accounts
                .iter()
                .filter(|a| a.unit == "requests" && a.capacity == "2")
                .count(),
            1
        );
        assert_eq!(
            overview
                .accounts
                .iter()
                .filter(|a| a.unit == "money" && a.capacity == "0.002")
                .count(),
            4
        );
        let loaded = store
            .load_validated_model_contract(&profile, now_ms().unwrap())
            .await
            .unwrap();
        let count = mederium_desktop::input_token_count::parse_input_count(
            br#"{"object":"response.input_tokens","input_tokens":1024}"#,
        )
        .unwrap();
        let estimate = loaded.contract.estimate_from_count(&count, 128).unwrap();
        assert_eq!(
            estimate.max_money_nano_usd,
            Some(mederium_domain::budget::MoneyBound::Tokens(1_344_000))
        );
        assert!(store.accounting_executions().await.unwrap().is_empty());
    }
    #[test]
    fn approval_is_closed_until_exact_limits_and_a_fresh_deadline_are_present() {
        let source = serde_json::json!({"authorized":true,"approval_id":uuid::Uuid::new_v4().to_string(),"endpoint":"https://api.openai.com/v1","model":"gpt-5.4-mini-2026-03-17","max_http_requests":2,"max_generations":1,"max_output_tokens":128,"max_money_nano_usd":2_000_000,"starts_at_ms":100,"expires_at_ms":1_800_100,"standard_nonregional_pricing":true,"evidence_directory":format!("F:/not-created-{}",uuid::Uuid::new_v4())});
        let approval: Approval = serde_json::from_value(source.clone()).unwrap();
        assert!(approval.validate(101).is_ok());
        for (name, value) in [
            ("authorized", serde_json::json!(false)),
            ("endpoint", serde_json::json!("http://localhost/v1")),
            ("model", serde_json::json!("another-model")),
            ("max_http_requests", serde_json::json!(3)),
            ("max_generations", serde_json::json!(2)),
            ("max_output_tokens", serde_json::json!(129)),
            ("max_money_nano_usd", serde_json::json!(2_000_001)),
            ("expires_at_ms", serde_json::json!(1_800_101)),
            ("standard_nonregional_pricing", serde_json::json!(false)),
        ] {
            let mut changed = source.clone();
            changed[name] = value;
            assert!(serde_json::from_value::<Approval>(changed)
                .unwrap()
                .validate(101)
                .is_err());
        }
        assert!(approval.validate(99).is_err());
        assert!(approval.validate(1_800_100).is_err());
    }
}
