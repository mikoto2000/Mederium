use super::Refusal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const TOKEN_SCALE: i128 = 1_000_000;

/// Immutable rates in integer minor units per million tokens. Output is the
/// provider's total output, including reasoning. No discounts are assumed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Pricing {
    pub id: Uuid,
    pub version: u32,
    pub currency: String,
    pub minor_unit_exponent: u8,
    pub input_per_million: i64,
    pub output_per_million: i64,
    pub count_fee: i64,
    pub generation_fee: i64,
    pub max_input_tokens: i64,
    pub max_request_cost: i64,
    pub includes_reasoning_in_output: bool,
    pub evidence_sha256: String,
    pub exact_settlement: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Cost {
    Confirmed(i64),
    Conservative(i64),
}

impl Pricing {
    pub(super) fn validate(&self, output_cap: u32) -> Result<(), Refusal> {
        if self.id.is_nil()
            || self.version == 0
            || self.currency.len() != 3
            || !self.currency.bytes().all(|byte| byte.is_ascii_uppercase())
            || self.minor_unit_exponent > 9
            || !self.includes_reasoning_in_output
            || self.max_input_tokens <= 0
            || ![
                self.input_per_million,
                self.output_per_million,
                self.count_fee,
                self.generation_fee,
                self.max_request_cost,
            ]
            .into_iter()
            .all(|value| value >= 0)
            || self.evidence_sha256.len() != 64
            || !self
                .evidence_sha256
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        {
            return Err(Refusal::Unapproved);
        }
        if self.count_fee > self.max_request_cost
            || self.generation(self.max_input_tokens, i64::from(output_cap))?
                > self.max_request_cost
        {
            return Err(Refusal::Limit);
        }
        Ok(())
    }

    fn generation(&self, input: i64, output: i64) -> Result<i64, Refusal> {
        if !(0..=self.max_input_tokens).contains(&input) || output < 0 {
            return Err(Refusal::Limit);
        }
        let components = i128::from(input) * i128::from(self.input_per_million)
            + i128::from(output) * i128::from(self.output_per_million);
        let total = (components / TOKEN_SCALE + i128::from(components % TOKEN_SCALE != 0))
            + i128::from(self.generation_fee);
        i64::try_from(total).map_err(|_| Refusal::Limit)
    }

    pub(super) fn settle(
        &self,
        input: Option<i64>,
        total_output: Option<i64>,
        max_output: u32,
        count: bool,
    ) -> Result<Cost, Refusal> {
        if input.is_some_and(|n| !(0..=self.max_input_tokens).contains(&n))
            || total_output.is_some_and(|n| !(0..=i64::from(max_output)).contains(&n))
        {
            return Err(Refusal::Limit);
        }
        let cost = match (self.exact_settlement, count, input, total_output) {
            (true, true, Some(_), None) => Cost::Confirmed(self.count_fee),
            (true, false, Some(input), Some(output)) => {
                Cost::Confirmed(self.generation(input, output)?)
            }
            _ => Cost::Conservative(self.max_request_cost),
        };
        if cost.amount() > self.max_request_cost {
            return Err(Refusal::Limit);
        }
        Ok(cost)
    }
}

impl Cost {
    pub(super) fn amount(self) -> i64 {
        match self {
            Self::Confirmed(amount) | Self::Conservative(amount) => amount,
        }
    }

    pub(super) fn classification(self) -> &'static str {
        match self {
            Self::Confirmed(_) => "Confirmed",
            Self::Conservative(_) => "Conservative",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contract() -> Pricing {
        Pricing {
            id: Uuid::new_v4(),
            version: 1,
            currency: "USD".into(),
            minor_unit_exponent: 6,
            input_per_million: 1_000_001,
            output_per_million: 2_000_001,
            count_fee: 3,
            generation_fee: 7,
            max_input_tokens: 100,
            max_request_cost: 148,
            includes_reasoning_in_output: true,
            evidence_sha256: "a".repeat(64),
            exact_settlement: true,
        }
    }

    #[test]
    fn exact_output_includes_reasoning_once_and_rounds_up() {
        let card = contract();
        card.validate(20).unwrap();
        assert_eq!(
            card.settle(Some(11), Some(3), 20, false),
            Ok(Cost::Confirmed(25))
        );
        assert_eq!(
            card.settle(Some(11), None, 20, true),
            Ok(Cost::Confirmed(3))
        );
        assert_eq!(
            card.settle(Some(11), None, 20, false),
            Ok(Cost::Conservative(148))
        );
    }

    #[tokio::test]
    async fn confirmed_charge_releases_only_the_proven_difference() {
        use super::super::Ledger;
        use crate::experiment::admission_contract::fixture;
        let path = std::env::temp_dir().join(format!("mederium-r11-{}.sqlite", Uuid::new_v4()));
        let (mut grant, mut claim) = fixture();
        let card = contract();
        grant.max_output_tokens = 20;
        claim.output_tokens = 20;
        grant.ceiling.cost = 148;
        grant.ceiling.tokens = 120;
        grant.experiment_limit.cost = 173;
        grant.trial_limit.cost = 173;
        grant.experiment_limit.tokens = 240;
        grant.trial_limit.tokens = 240;
        grant.pricing = Some(card.clone());
        let ledger = Ledger::create(&path, &grant).await.unwrap();
        ledger.reserve(&claim, 10).await.unwrap();
        let settled = card.settle(Some(11), Some(3), 30, false).unwrap();
        // A second request can fit only after the first confirmation.
        assert_eq!(ledger.totals(&grant.trial).await.unwrap().held.cost, 148);
        ledger
            .settle_cost(&claim, 1, 14, settled, None)
            .await
            .unwrap();
        ledger
            .settle_cost(&claim, 1, 14, settled, None)
            .await
            .unwrap();
        let totals = ledger.totals(&grant.trial).await.unwrap();
        assert_eq!(
            (
                totals.confirmed_cost,
                totals.conservative_cost,
                totals.held.cost
            ),
            (25, 0, 0)
        );
        claim.execution = Uuid::new_v4();
        ledger.reserve(&claim, 11).await.unwrap();
        assert_eq!(
            card.settle(Some(101), Some(3), 30, false),
            Err(Refusal::Limit)
        );
        ledger.record_overrun(&claim, 1).await.unwrap();
        ledger.record_overrun(&claim, 1).await.unwrap();
        ledger.close().await;
        let reopened = Ledger::open(&path).await.unwrap();
        let totals = reopened.totals(&grant.trial).await.unwrap();
        assert_eq!((totals.held.cost, totals.overrun_count), (148, 1));
        reopened.close().await;
        std::fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn https_reservation_requires_reviewed_source_for_the_exact_model_and_route() {
        use super::super::{Allocation, Lease, Ledger, ResourceCondition, TransportClass};
        use crate::experiment::admission_contract::fixture;
        let path = std::env::temp_dir().join(format!("price-evidence-{}.sqlite", Uuid::new_v4()));
        let (mut grant, mut claim) = fixture();
        grant.transport = TransportClass::Https;
        claim.transport = TransportClass::Https;
        let lease = Uuid::new_v4();
        grant.resource = ResourceCondition::Unrestricted { lease: Some(lease) };
        grant.max_output_tokens = 20;
        claim.output_tokens = 20;
        grant.ceiling.cost = 148;
        grant.ceiling.tokens = 120;
        grant.experiment_limit.cost = 296;
        grant.trial_limit = grant.experiment_limit;
        grant.pricing = Some(contract());
        let mut evidence = super::super::evidence::synthetic(&mut grant);
        let ledger = Ledger::create(&path, &grant).await.unwrap();
        ledger
            .fixture_allocation(
                &grant,
                &Lease {
                    id: lease,
                    experiment: grant.experiment,
                    trial: grant.trial,
                    keys: vec!["fixture".into()],
                    allocation: Allocation::UnrestrictedAuthorized,
                    allocation_proof_sha256: "b".repeat(64),
                    valid_until_ms: 1000,
                    observation: None,
                },
            )
            .await
            .unwrap();
        assert_eq!(
            ledger.reserve(&claim, 10).await,
            Err(Refusal::MissingEvidence)
        );
        evidence.source_text.push('x');
        assert_eq!(
            ledger.register_pricing_evidence(&evidence).await,
            Err(Refusal::MissingEvidence)
        );
        evidence.source_text.pop();
        evidence.terms.model.push('x');
        assert_eq!(
            ledger.register_pricing_evidence(&evidence).await,
            Err(Refusal::MissingEvidence)
        );
        evidence.terms.model.pop();
        ledger.register_pricing_evidence(&evidence).await.unwrap();
        ledger.register_pricing_evidence(&evidence).await.unwrap();
        grant.version += 1;
        grant.model.push('x');
        claim.approval_version = grant.version;
        claim.model = grant.model.clone();
        ledger.authorize(&grant).await.unwrap();
        assert_eq!(
            ledger.reserve(&claim, 10).await,
            Err(Refusal::MissingEvidence)
        );
        grant.version += 1;
        grant.model.pop();
        claim.approval_version = grant.version;
        claim.model = grant.model.clone();
        ledger.authorize(&grant).await.unwrap();
        ledger.reserve(&claim, 10).await.unwrap();
        ledger.close().await;
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn invalid_bound_or_overrun_fails_closed() {
        let mut card = contract();
        assert_eq!(
            card.settle(Some(101), Some(1), 20, false),
            Err(Refusal::Limit)
        );
        assert_eq!(
            card.settle(Some(1), Some(21), 20, false),
            Err(Refusal::Limit)
        );
        card.input_per_million = i64::MAX;
        card.max_input_tokens = i64::MAX;
        assert_eq!(card.validate(20), Err(Refusal::Limit));
        card.includes_reasoning_in_output = false;
        assert_eq!(card.validate(20), Err(Refusal::Unapproved));
    }
}
