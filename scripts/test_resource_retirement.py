"""Generation-2 must not depend on retired pricing or legacy HTTP composition."""
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]


class ResourceRetirementTests(unittest.TestCase):
    def source(self, name):
        return (ROOT / 'crates/mederium-desktop/src' / name).read_text(encoding='utf-8-sig')

    def test_capability_lookup_does_not_import_pricing_storage(self):
        self.assertNotIn('crate::model_contract_storage', self.source('resource_model.rs'))

    def test_resource_admission_does_not_import_the_legacy_http_gateway(self):
        for name in ['resource_binding.rs', 'resource_probe.rs']:
            with self.subTest(source=name):
                self.assertNotIn('crate::native_gateway::', self.source(name))

    def test_connection_probe_does_not_use_world_reservations(self):
        self.assertNotIn('resource_world_holds', self.source('resource_probe.rs'))
        for name in ['resourceApplication.ts', 'ResourceRecovery.tsx']:
            with self.subTest(source=name):
                source = (ROOT / 'ui/src' / name).read_text(encoding='utf-8-sig')
                self.assertNotIn('retainedWorldTokens', source)

    def test_usage_exports_do_not_project_reservations(self):
        self.assertNotIn('pub held:', self.source('resource_ledger/usage_report.rs'))
        self.assertNotIn('pub reservation:', self.source('resource_player/administration.rs'))

    def test_dispatch_uses_confirmed_energy(self):
        sql = self.source('resource_ledger/executions.rs')
        self.assertNotRegex(sql, r'\be\.raw\s*>\s*e\.held\b')

    def test_compiled_ui_has_no_detached_legacy_modules(self):
        root=(ROOT/'ui/src').resolve()
        visited=set()
        pending=[root/'main.tsx',root/'memory-dev-main.tsx']
        while pending:
            path=pending.pop().resolve()
            if path in visited or not path.exists():
                continue
            visited.add(path)
            if path.suffix not in ('.ts','.tsx'):
                continue
            source=path.read_text(encoding='utf-8-sig')
            for spec in re.findall(r'''(?:from\s*|import\s*|import\s*\(\s*)["'](\.[^"']+)["']''',source):
                imported=path.parent/spec
                candidates=[imported] if imported.suffix!='.js' else [imported.with_suffix('.ts'),imported.with_suffix('.tsx')]
                pending.extend(p for p in candidates if p.exists())
        detached=[str(p.relative_to(root)) for p in root.rglob('*') if p.is_file() and p.suffix in ('.ts','.tsx') and not p.name.endswith('.d.ts') and p.resolve() not in visited]
        self.assertEqual(sorted(detached),[],'tsc must not compile a parallel legacy application')

    def test_power_adapter_does_not_depend_on_the_legacy_driver(self):
        # Each obsolete native component is retired independently, with its
        # replacement evidence, instead of removing the whole graph at once.
        self.assertNotIn('crate::driver',self.source('power.rs'))

    def test_product_does_not_compile_the_retired_world_actor(self):
        self.assertNotIn('pub mod driver;', self.source('lib.rs'))
        for path in ['driver.rs', 'driver']:
            self.assertFalse((ROOT / 'crates/mederium-desktop/src' / path).exists())

    def test_product_has_no_legacy_gateway_entry(self):
        for module in ['native_gateway', 'counted_tls_tests']:
            self.assertNotRegex(self.source('lib.rs'), rf'\bmod {module};')

    def test_resource_management_does_not_delegate_to_financial_commands(self):
        self.assertNotIn('management::Change', self.source('resource_management.rs'))
        self.assertNotIn('.accept_management(', self.source('generation2/management.rs'))
        self.assertNotIn('crate::management::PendingView', self.source('resource_player.rs'))

    def test_shared_stopped_guard_is_not_owned_by_financial_definitions(self):
        self.assertFalse((ROOT / 'crates/mederium-desktop/src/budget_definitions.rs').exists())
        self.assertIn('async fn ensure_stopped_in', self.source('storage/lifecycle.rs'))

    def test_resource_scene_does_not_depend_on_the_legacy_turn_machine_adapter(self):
        for name in ['generation2/management.rs', 'generation2/turns.rs',
                     'resource_payload.rs', 'resource_player.rs', 'resource_player/management.rs']:
            with self.subTest(source=name):
                self.assertNotRegex(self.source(name), r'\bturns::(?:\{|ThemeNotice|apply_theme|receipt_exists|save_receipt|experience_payload)')

    def test_current_memory_payloads_do_not_depend_on_legacy_financial_composition(self):
        for name in ['memory/resource.rs', 'memory/resource_count.rs', 'memory/resource_recovery.rs']:
            with self.subTest(source=name):
                self.assertNotRegex(self.source(name), r'\b(?:native::meter_request|runner::summary_request)')
                self.assertNotIn('mederium_engine::gateway::', self.source(name))

    def test_player_memory_has_no_retired_money_projection(self):
        source = self.source('memory/player.rs')
        for obsolete in ['PlayerMemoryHold', 'PlayerMemoryReview', 'PlayerMemoryReceipt',
                         'worst_money_nano_usd', 'player_memory_notices', 'inference_evidence']:
            self.assertNotIn(obsolete, source)
        self.assertIn('pub enum MemoryRecoveryChoice', self.source('memory/recovery_choice.rs'))
        self.assertNotRegex(self.source('memory/mod.rs'), r'pub use recovery::.*MemoryRecoveryChoice')

    def test_g2_accounting_projection_does_not_call_legacy_reconciliation(self):
        projection = self.source('resource_player/administration.rs')
        self.assertIn('Vec<PlayerAccountingExecution>', projection)
        self.assertIn('FROM resource_executions e', projection)
        for name in ['resource_player.rs', 'resource_player/administration.rs', 'application.rs']:
            with self.subTest(source=name):
                self.assertNotIn('reconciliation::', self.source(name))
                self.assertNotRegex(self.source(name), r'\.(?:accounting_executions|accounting_execution|reconcile_execution)\s*\(')

    def test_product_has_no_retired_financial_native_binding(self):
        for module in ['inference_binding', 'transport_evidence', 'reconciliation']:
            self.assertNotRegex(self.source('lib.rs'), rf'\bmod {module};')
            self.assertFalse((ROOT / 'crates/mederium-desktop/src' / f'{module}.rs').exists())
        self.assertNotIn('mod native;', self.source('memory/mod.rs'))
        self.assertFalse((ROOT / 'crates/mederium-desktop/src/memory/native.rs').exists())

    def test_product_has_no_legacy_financial_memory_recovery(self):
        self.assertNotRegex(self.source('memory/mod.rs'), r'\bmod recovery;')
        self.assertNotIn('pub use recovery::', self.source('memory/mod.rs'))
        self.assertFalse((ROOT / 'crates/mederium-desktop/src/memory/recovery.rs').exists())

    def test_shared_memory_no_longer_loads_legacy_native_pricing_contracts(self):
        for name in ['memory/mod.rs', 'memory/snapshot.rs', 'memory/steps.rs']:
            with self.subTest(source=name):
                self.assertNotIn('model_contract', self.source(name))
                self.assertNotIn('contract_semantics', self.source(name))

    def test_memory_has_no_retired_mock_entry_or_legacy_planner_fixture(self):
        self.assertNotIn('pub fn mock(', self.source('memory/mod.rs'))
        self.assertNotIn('pub async fn begin_memory_job(', self.source('memory/snapshot.rs'))
        self.assertNotIn('pub async fn plan_memory_step(', self.source('memory/steps.rs'))
        self.assertFalse((ROOT / 'crates/mederium-desktop/tests/memory_storage.rs').exists())

    def test_memory_snapshot_has_no_legacy_contract_switch(self):
        self.assertNotIn('resource: bool', self.source('memory/snapshot.rs'))
        self.assertNotIn('begin_memory_job_with_contract', self.source('memory/snapshot.rs'))

    def test_memory_execution_checks_have_no_legacy_financial_fallback(self):
        for name in ['memory/steps.rs', 'memory/candidates.rs']:
            with self.subTest(source=name):
                self.assertNotRegex(self.source(name), r'\b(?:FROM|JOIN|INTO|UPDATE)\s+(?:executions|reservations|native_input_count_intents|native_execution_bindings)\b')
                self.assertNotIn('Self::check_guard(', self.source(name))
                self.assertNotIn('MockScalars-v1', self.source(name))
        self.assertNotIn('const SUMMARY_REVISION:', self.source('memory/mod.rs'))

    def test_memory_head_commit_has_no_obsolete_prompt_guard_switch(self):
        self.assertNotIn('if job.context.prompt_revision == RESOURCE_SUMMARY_REVISION', self.source('memory/commit.rs'))
        self.assertIn('resource::accounted_with_workflow_in', self.source('memory/commit.rs'))
        self.assertIn('coverage(&mut tx, &job, &root)', self.source('memory/commit.rs'))

    def test_route_consent_has_no_alpha_generation_selector(self):
        source = self.source('route_consents.rs')
        self.assertNotIn('generation2: bool', source)
        self.assertNotRegex(source, r'\bFROM executions\b')

    def test_credentials_and_transport_have_no_alpha_authenticated_entry(self):
        source = self.source('credential_commands.rs')
        self.assertNotRegex(source, r'\bCredentialVault\b')
        self.assertNotIn('async fn mutate_credential<', source)
        self.assertNotRegex(source, r'\bFROM executions\b')
        transport = self.source('transport.rs')
        self.assertNotIn('pub async fn authenticated(', transport)
        self.assertNotIn('pub async fn authenticated_at_endpoint(', transport)

    def test_product_has_no_retired_fixed_account_gateway(self):
        self.assertNotIn('mederium_engine::gateway::', self.source('storage.rs'))
        self.assertNotIn('pub mod gateway;',
            (ROOT / 'crates/mederium-engine/src/lib.rs').read_text(encoding='utf-8-sig'))
        for path in ['crates/mederium-engine/src/gateway.rs',
                     'crates/mederium-desktop/tests/gateway.rs']:
            self.assertFalse((ROOT / path).exists())

    def test_product_has_no_retired_money_budget_overview(self):
        self.assertNotIn('pub mod budget_overview;', self.source('lib.rs'))
        for path in ['crates/mederium-desktop/src/budget_overview.rs',
                     'crates/mederium-desktop/tests/budget_overview.rs']:
            self.assertFalse((ROOT / path).exists())

    def test_product_has_no_retired_fee_and_usage_writer(self):
        for name in ['inference_evidence', 'fee_facts']:
            self.assertNotIn(f'pub mod {name};', self.source('lib.rs'))
            self.assertFalse((ROOT / 'crates/mederium-desktop/src' / f'{name}.rs').exists())
        self.assertFalse((ROOT / 'crates/mederium-desktop/tests/inference_evidence.rs').exists())

    def test_retired_money_consent_is_not_a_product_api(self):
        self.assertFalse((ROOT / 'crates/mederium-desktop/src/money_policy.rs').exists())
        self.assertNotIn('pub mod money_policy;', self.source('lib.rs'))
        self.assertFalse((ROOT / 'crates/mederium-desktop/tests/money_policy.rs').exists())

    def test_product_has_no_retired_pricing_contract_modules(self):
        for name in ['model_contract', 'model_contract_storage']:
            self.assertNotIn(f'pub mod {name};', self.source('lib.rs'))
            for directory in ['src', 'tests']:
                self.assertFalse((ROOT / 'crates/mederium-desktop' / directory / f'{name}.rs').exists())
        self.assertFalse((ROOT / 'crates/mederium-desktop/src/model_contract_storage/confirmation.rs').exists())

    def test_product_has_no_retired_request_method_view(self):
        self.assertNotIn('pub mod connection_methods;', self.source('lib.rs'))
        self.assertFalse((ROOT / 'crates/mederium-desktop/src/connection_methods.rs').exists())

    def test_shared_pool_ownership_is_independent_of_legacy_accounting(self):
        source = self.source('storage.rs')
        self.assertIn('pub use pool::SqliteStore;', source)
        self.assertNotIn('SqliteConnectOptions', source)
        self.assertNotIn('async fn reserve_budget_plan', source)
        pool = self.source('storage/pool.rs')
        for dependency in ['settlement', 'budget_', 'MIGRATIONS', 'reserve_budget_plan']:
            self.assertNotIn(dependency, pool)

    def test_product_has_no_retired_financial_component(self):
        modules = ['budget_activity', 'budget_amounts', 'budget_calendar_storage',
                   'budget_debt', 'budget_definitions', 'budget_management',
                   'budget_periods', 'budget_timezone', 'connection_holds',
                   'money_policy', 'management', 'turns']
        for name in modules:
            with self.subTest(module=name):
                self.assertNotRegex(self.source('lib.rs'), rf'\bmod {name};')
                self.assertFalse((ROOT / 'crates/mederium-desktop/src' / f'{name}.rs').exists())
        self.assertNotIn('legacy_financial', self.source('storage.rs'))
        self.assertFalse((ROOT / 'crates/mederium-desktop/src/storage/legacy_financial.rs').exists())
        self.assertTrue((ROOT / 'crates/mederium-desktop/src/storage/lifecycle.rs').is_file())
        self.assertTrue((ROOT / 'crates/mederium-desktop/src/resource_ledger/connection_holds.rs').is_file())
        self.assertTrue((ROOT / 'crates/mederium-desktop/src/budget_calendar.rs').is_file())

    def test_old_alpha_sql_sources_are_retired(self):
        self.assertEqual(list((ROOT / 'crates/mederium-desktop/migrations').glob('*.sql')), [])
        self.assertTrue((ROOT / 'crates/mederium-desktop/schema/resources_0028.sql').is_file())

    def test_old_fixed_energy_turn_machine_is_retired_but_experiences_remain(self):
        source = (ROOT / 'crates/mederium-engine/src/turn.rs').read_text(encoding='utf-8-sig')
        for obsolete in ['TurnMachine', 'TurnSnapshot', 'AgentInput', 'AgentContext', 'participation(']:
            self.assertNotIn(obsolete, source)
        self.assertIn('pub enum Experience', source)
        self.assertIn('pub struct Decision', source)
        self.assertFalse((ROOT / 'crates/mederium-engine/tests/turn_machine.rs').exists())

    def test_domain_keeps_shared_clock_usage_and_settlement_without_old_money_rules(self):
        root = ROOT / 'crates/mederium-domain/src'
        for name in ['debt', 'origin', 'plan', 'pricing', 'settings']:
            self.assertFalse((root / 'budget' / f'{name}.rs').exists())
        budget = (root / 'budget.rs').read_text(encoding='utf-8-sig')
        self.assertNotIn('pub struct Balance', budget)
        self.assertIn('ClockReading', budget)
        self.assertIn('TokenUsage', budget)
        turn = (root / 'turn.rs').read_text(encoding='utf-8-sig')
        for obsolete in ['pub struct Scheduler', 'pub enum Lifecycle', 'pub fn participation', 'pub struct Candidate']:
            self.assertNotIn(obsolete, turn)
        self.assertIn('pub fn validated_utterance', turn)
        self.assertIn('pub fn settlement(', (root / 'lib.rs').read_text(encoding='utf-8-sig'))

    def test_product_disabled_mode_does_not_name_a_fake_backend(self):
        source = self.source('inference_mode.rs')
        self.assertIn('Self::Disabled => "Disabled"', source)
        self.assertNotIn('Mock', source)
        schema = (ROOT / 'crates/mederium-desktop/schema/resources_0015.sql').read_text(encoding='utf-8-sig')
        self.assertIn("INSERT INTO inference_mode VALUES(1,'Disabled',0)", schema)
        self.assertNotIn("'Mock'", schema)


if __name__ == '__main__':
    unittest.main()
