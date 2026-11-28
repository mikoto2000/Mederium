//! Native validation and immutable model/tariff facts. No HTTP or secret data.
use crate::{
    budget_amounts::parse_budget_amount,
    catalog::{normalize_profile, ProfileDto},
};
use mederium_domain::{
    budget::{BillingClass, BudgetUnit, CachePricing, InferenceEstimate, Pricing, TokenPrices},
    Error,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvidenceDto {
    pub source: String,
    pub confirmed_at_ms: i64,
    pub expires_at_ms: i64,
}
impl EvidenceDto {
    fn validate(&self, now_ms: i64) -> Result<(), Error> {
        if self.source.trim().is_empty()
            || self.source.len() > 1000
            || self.source.chars().any(char::is_control)
            || jiff::Timestamp::from_millisecond(self.confirmed_at_ms).is_err()
            || jiff::Timestamp::from_millisecond(self.expires_at_ms).is_err()
            || self.expires_at_ms <= self.confirmed_at_ms
        {
            return Err(Error::InvalidInput);
        }
        if self.confirmed_at_ms > now_ms || self.expires_at_ms <= now_ms {
            return Err(Error::GateClosed);
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InputEstimationDto {
    pub policy: String,
    pub bytes_per_token: u32,
    pub fixed_overhead_tokens: u32,
    pub safety_margin_tokens: u32,
    pub evidence: EvidenceDto,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum CachePricingDto {
    NoDiscount,
    Discount { money_per_million: String },
    UnknownDiscount,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum PricingDto {
    Unknown,
    VerifiedNoCharge {
        evidence: EvidenceDto,
    },
    /// The verified contract charges once for every responded request. This
    /// does not claim that all providers bill failed requests this way.
    FixedRequest {
        money_per_request: String,
        evidence: EvidenceDto,
    },
    Tokens {
        input_per_million: String,
        output_per_million: String,
        cache: CachePricingDto,
        request_fee: String,
        rounding: String,
        all_charged_components_known: bool,
        evidence: EvidenceDto,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelContractDto {
    pub adapter: String,
    pub output_parameter: String,
    pub capabilities: EvidenceDto,
    pub estimation: InputEstimationDto,
    pub pricing: PricingDto,
}
fn money(value: &str) -> Result<i64, Error> {
    parse_budget_amount(BudgetUnit::MoneyNanoUsd, value)
}
impl PricingDto {
    fn validated(&self, billing: &str, now_ms: i64) -> Result<Pricing, Error> {
        match self {
            Self::Unknown => Err(Error::GateClosed),
            Self::VerifiedNoCharge { evidence } => {
                evidence.validate(now_ms)?;
                if billing != "VerifiedNoCharge" {
                    return Err(Error::GateClosed);
                }
                Ok(Pricing::VerifiedNoCharge)
            }
            Self::FixedRequest {
                money_per_request,
                evidence,
            } => {
                evidence.validate(now_ms)?;
                if billing != "Paid" {
                    return Err(Error::GateClosed);
                }
                let fee = money(money_per_request)?;
                if fee <= 0 {
                    return Err(Error::InvalidInput);
                }
                Ok(Pricing::FixedRequest(fee))
            }
            Self::Tokens {
                input_per_million,
                output_per_million,
                cache,
                request_fee,
                rounding,
                all_charged_components_known,
                evidence,
            } => {
                evidence.validate(now_ms)?;
                if billing != "Paid"
                    || rounding != "PerBucketCeilingNanoUsd"
                    || !all_charged_components_known
                {
                    return Err(Error::GateClosed);
                }
                let cache = match cache {
                    CachePricingDto::NoDiscount => CachePricing::NoDiscount,
                    CachePricingDto::Discount { money_per_million } => {
                        CachePricing::Discount(money(money_per_million)?)
                    }
                    CachePricingDto::UnknownDiscount => CachePricing::UnknownDiscount,
                };
                Ok(Pricing::Tokens(TokenPrices::new(
                    money(input_per_million)?,
                    money(output_per_million)?,
                    cache,
                    money(request_fee)?,
                )?))
            }
        }
    }
}
/// An owned copy, so edits cannot change an existing execution's tariff or
/// output limits. Persistence/revision CAS is the native planner's next layer.
pub struct ValidatedModelContract {
    profile: ProfileDto,
    spec: ModelContractDto,
    pricing: Pricing,
}
impl ValidatedModelContract {
    pub fn new(profile: &ProfileDto, spec: &ModelContractDto, now_ms: i64) -> Result<Self, Error> {
        if profile.revision <= 0 || profile.id.is_empty() {
            return Err(Error::InvalidInput);
        }
        jiff::Timestamp::from_millisecond(now_ms).map_err(|_| Error::InvalidInput)?;
        let profile = normalize_profile(profile.clone())?;
        if !matches!(profile.verification.as_str(), "Manual" | "DocVerified") {
            return Err(Error::GateClosed);
        }
        let confirmed: jiff::Timestamp = profile
            .confirmed_at
            .parse()
            .map_err(|_| Error::InvalidInput)?;
        if confirmed.as_millisecond() > now_ms {
            return Err(Error::GateClosed);
        }
        if !matches!(
            spec.adapter.as_str(),
            "OpenAIChatCompletions" | "OpenRouterChatCompletions" | "CompatibleChatCompletions"
        ) || !matches!(
            spec.output_parameter.as_str(),
            "max_tokens" | "max_completion_tokens"
        ) {
            return Err(Error::InvalidInput);
        }
        spec.capabilities.validate(now_ms)?;
        spec.estimation.evidence.validate(now_ms)?;
        if spec.estimation.policy != "UnverifiedUtf8Bytes" || spec.estimation.bytes_per_token == 0 {
            return Err(Error::InvalidInput);
        }
        let pricing = spec.pricing.validated(&profile.billing_class, now_ms)?;
        Ok(Self {
            profile,
            spec: spec.clone(),
            pricing,
        })
    }
    pub fn pricing(&self) -> Pricing {
        self.pricing
    }
    pub fn profile(&self) -> &ProfileDto {
        &self.profile
    }
    pub fn spec(&self) -> &ModelContractDto {
        &self.spec
    }
    /// Estimate the entire serialized request, not just the conversational
    /// text. This heuristic never becomes a guaranteed token upper bound.
    pub fn estimate(
        &self,
        serialized_request_bytes: usize,
        max_output: u32,
    ) -> Result<InferenceEstimate, Error> {
        if serialized_request_bytes > 1024 * 1024
            || max_output == 0
            || max_output > self.profile.max_output
        {
            return Err(Error::InvalidInput);
        }
        let bytes = i64::try_from(serialized_request_bytes).map_err(|_| Error::Overflow)?;
        let divisor = i64::from(self.spec.estimation.bytes_per_token);
        let input = (bytes + divisor - 1) / divisor
            + i64::from(self.spec.estimation.fixed_overhead_tokens)
            + i64::from(self.spec.estimation.safety_margin_tokens);
        let max_output = i64::from(max_output);
        if input.checked_add(max_output).ok_or(Error::Overflow)?
            > i64::from(self.profile.context_limit)
        {
            return Err(Error::InvalidInput);
        }
        let billing = match self.pricing {
            Pricing::VerifiedNoCharge => BillingClass::VerifiedNoCharge,
            _ => BillingClass::Paid,
        };
        let max_money_nano_usd = self.pricing.reservation_bound(input, max_output, false)?;
        Ok(InferenceEstimate {
            input_tokens: input,
            max_output_tokens: max_output,
            context_limit: i64::from(self.profile.context_limit),
            token_bound_guaranteed: false,
            billing,
            max_money_nano_usd,
        })
    }
}
