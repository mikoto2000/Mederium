use super::MoneyBound;
use crate::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenUsage {
    input: i64,
    output: i64,
    cached_input: Option<i64>,
    reasoning_output: Option<i64>,
}
impl TokenUsage {
    pub fn new(
        input: i64,
        output: i64,
        cached_input: Option<i64>,
        reasoning_output: Option<i64>,
    ) -> Result<Self, Error> {
        if input < 0
            || output < 0
            || cached_input.is_some_and(|v| v < 0 || v > input)
            || reasoning_output.is_some_and(|v| v < 0 || v > output)
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            input,
            output,
            cached_input,
            reasoning_output,
        })
    }
    pub fn input_tokens(&self) -> i64 {
        self.input
    }
    pub fn output_tokens(&self) -> i64 {
        self.output
    }
    pub fn cached_input_tokens(&self) -> Option<i64> {
        self.cached_input
    }
    pub fn reasoning_output_tokens(&self) -> Option<i64> {
        self.reasoning_output
    }
    pub fn total_tokens(&self) -> Result<i64, Error> {
        self.input.checked_add(self.output).ok_or(Error::Overflow)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CachePricing {
    NoDiscount,
    Discount(i64),
    /// The contract permits a discount at most equal to the full input rate,
    /// but its exact value is absent. It cannot establish a known actual fee.
    UnknownDiscount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenPrices {
    input_per_million: i64,
    output_per_million: i64,
    cache: CachePricing,
    request_fee: i64,
}

fn bucket(tokens: i64, rate: i64) -> Result<i64, Error> {
    let product = i128::from(tokens)
        .checked_mul(i128::from(rate))
        .ok_or(Error::Overflow)?;
    let rounded = product.checked_add(999_999).ok_or(Error::Overflow)? / 1_000_000;
    i64::try_from(rounded).map_err(|_| Error::Overflow)
}

impl TokenPrices {
    /// Rates and the optional request component are nano USD. This models an
    /// explicitly selected per-bucket ceiling contract, not every provider's
    /// billing rules or discounts. The adapter must verify that contract.
    pub fn new(
        input_per_million: i64,
        output_per_million: i64,
        cache: CachePricing,
        request_fee: i64,
    ) -> Result<Self, Error> {
        if input_per_million < 0
            || output_per_million < 0
            || request_fee < 0
            || (input_per_million == 0 && output_per_million == 0)
            || matches!(cache,CachePricing::Discount(rate) if rate<0||rate>input_per_million)
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            input_per_million,
            output_per_million,
            cache,
            request_fee,
        })
    }
    fn full_input_bound(&self, input: i64, output: i64) -> Result<i64, Error> {
        // Two fractional input buckets can each round upward. Their sum is at
        // most the undiscounted ceiling plus one nano USD. An integral bucket
        // cannot cause that additional rounding, and no split exists below 2.
        let fractional_cache = match self.cache {
            CachePricing::NoDiscount => false,
            CachePricing::Discount(rate) => rate % 1_000_000 != 0,
            CachePricing::UnknownDiscount => true,
        };
        let rounding_allowance =
            i64::from(input >= 2 && self.input_per_million % 1_000_000 != 0 && fractional_cache);
        let input = bucket(input, self.input_per_million)?;
        let output = bucket(output, self.output_per_million)?;
        self.request_fee
            .checked_add(input)
            .and_then(|v| v.checked_add(output))
            .and_then(|v| v.checked_add(rounding_allowance))
            .ok_or(Error::Overflow)
    }
    fn usage_money(&self, usage: TokenUsage) -> Result<Option<i64>, Error> {
        let cached = match (self.cache, usage.cached_input) {
            (CachePricing::NoDiscount, _) => 0,
            (_, Some(value)) => value,
            (_, None) if usage.input == 0 => 0,
            _ => return Ok(None),
        };
        let cache_rate = match self.cache {
            CachePricing::NoDiscount => self.input_per_million,
            CachePricing::Discount(rate) => rate,
            CachePricing::UnknownDiscount if cached > 0 => return Ok(None),
            CachePricing::UnknownDiscount => self.input_per_million,
        };
        let uncached = bucket(usage.input - cached, self.input_per_million)?;
        let cached = bucket(cached, cache_rate)?;
        let output = bucket(usage.output, self.output_per_million)?;
        let total = self
            .request_fee
            .checked_add(uncached)
            .and_then(|v| v.checked_add(cached))
            .and_then(|v| v.checked_add(output))
            .ok_or(Error::Overflow)?;
        Ok(Some(total))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pricing {
    Unknown,
    VerifiedNoCharge,
    FixedRequest(i64),
    Tokens(TokenPrices),
}
impl Pricing {
    pub fn reservation_bound(
        &self,
        input: i64,
        max_output: i64,
        token_bound_guaranteed: bool,
    ) -> Result<Option<MoneyBound>, Error> {
        if input < 0 || max_output <= 0 {
            return Err(Error::InvalidInput);
        }
        input.checked_add(max_output).ok_or(Error::Overflow)?;
        match self {
            Self::Unknown => Err(Error::GateClosed),
            Self::VerifiedNoCharge => Ok(None),
            Self::FixedRequest(fee) if *fee > 0 => Ok(Some(MoneyBound::FixedRequest(*fee))),
            Self::FixedRequest(_) => Err(Error::InvalidInput),
            Self::Tokens(prices) if token_bound_guaranteed => Ok(Some(MoneyBound::Tokens(
                prices.full_input_bound(input, max_output)?,
            ))),
            Self::Tokens(_) => Err(Error::GateClosed),
        }
    }
    pub fn settlement_money(
        &self,
        transport_confirmed: bool,
        usage: Option<TokenUsage>,
    ) -> Result<Option<i64>, Error> {
        if *self == Self::VerifiedNoCharge {
            return Ok(Some(0));
        }
        if !transport_confirmed {
            return Ok(None);
        }
        match self {
            Self::Unknown => Ok(None),
            Self::VerifiedNoCharge => Ok(Some(0)),
            Self::FixedRequest(fee) if *fee > 0 => Ok(Some(*fee)),
            Self::FixedRequest(_) => Err(Error::InvalidInput),
            Self::Tokens(prices) => usage.map(|v| prices.usage_money(v)).unwrap_or(Ok(None)),
        }
    }
}
