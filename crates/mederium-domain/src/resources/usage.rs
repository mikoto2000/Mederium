//! Token evidence is distinct from a reservation upper bound.
use crate::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Reported,
    Tokenizer,
    ConservativeEstimate,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quantity {
    Unknown,
    Known { tokens: i64, source: Source },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReportedUsage {
    input: Option<i64>,
    output: Option<i64>,
    cached_input: Option<i64>,
    reasoning_output: Option<i64>,
    reported_total: Option<i64>,
}
impl ReportedUsage {
    pub fn new(
        input: Option<i64>,
        output: Option<i64>,
        cached_input: Option<i64>,
        reasoning_output: Option<i64>,
        reported_total: Option<i64>,
    ) -> Result<Self, Error> {
        if [
            input,
            output,
            cached_input,
            reasoning_output,
            reported_total,
        ]
        .into_iter()
        .flatten()
        .any(|n| n < 0)
            || cached_input.is_some_and(|n| input.is_none_or(|total| n > total))
            || reasoning_output.is_some_and(|n| output.is_none_or(|total| n > total))
        {
            return Err(Error::InvalidInput);
        }
        let known = input
            .unwrap_or(0)
            .checked_add(output.unwrap_or(0))
            .ok_or(Error::Overflow)?;
        if reported_total.is_some_and(|total| total < known) {
            return Err(Error::InvalidInput);
        }
        if let (Some(input), Some(output)) = (input, output) {
            let total = input.checked_add(output).ok_or(Error::Overflow)?;
            if reported_total.is_some_and(|n| n != total) {
                return Err(Error::InvalidInput);
            }
        }
        Ok(Self {
            input,
            output,
            cached_input,
            reasoning_output,
            reported_total,
        })
    }
    pub fn input(&self) -> Option<i64> {
        self.input
    }
    pub fn output(&self) -> Option<i64> {
        self.output
    }
    pub fn cached_input(&self) -> Option<i64> {
        self.cached_input
    }
    pub fn reasoning_output(&self) -> Option<i64> {
        self.reasoning_output
    }
    pub fn reported_total(&self) -> Option<i64> {
        self.reported_total
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Report {
    Missing,
    Invalid,
    Valid(ReportedUsage),
}
/// The native estimator must establish complete coverage independently of the
/// observed number. Visible response text alone cannot cover hidden reasoning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalCounts {
    input: Option<i64>,
    output: Option<i64>,
}
impl LocalCounts {
    pub fn new(
        input: Option<i64>,
        output: Option<i64>,
        covers_input: bool,
        covers_output: bool,
    ) -> Result<Self, Error> {
        if [input, output].into_iter().flatten().any(|n| n < 0) {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            input: input.filter(|_| covers_input),
            output: output.filter(|_| covers_output),
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NormalizedUsage {
    reported: Option<ReportedUsage>,
    usable_reported_total: Option<i64>,
    input: Quantity,
    output: Quantity,
}
impl NormalizedUsage {
    pub fn resolve(
        report: Report,
        tokenizer: Option<LocalCounts>,
        estimate: Option<LocalCounts>,
    ) -> Result<Self, Error> {
        let report = match report {
            Report::Invalid => return Err(Error::InvalidInput),
            Report::Missing => None,
            Report::Valid(report) => Some(report),
        };
        let pick = |reported: Option<i64>, counted: Option<i64>, estimated: Option<i64>| {
            [
                (reported, Source::Reported),
                (counted, Source::Tokenizer),
                (estimated, Source::ConservativeEstimate),
            ]
            .into_iter()
            .find_map(|(tokens, source)| tokens.map(|tokens| Quantity::Known { tokens, source }))
            .unwrap_or(Quantity::Unknown)
        };
        let usage = Self {
            reported: report,
            usable_reported_total: None,
            input: pick(
                report.and_then(|n| n.input),
                tokenizer.and_then(|n| n.input),
                estimate.and_then(|n| n.input),
            ),
            output: pick(
                report.and_then(|n| n.output),
                tokenizer.and_then(|n| n.output),
                estimate.and_then(|n| n.output),
            ),
        };
        if let (Some(expected), Ok(Some(actual))) =
            (report.and_then(|r| r.reported_total), usage.total())
        {
            if expected != actual {
                return Err(Error::InvalidInput);
            }
        }
        Ok(usage)
    }
    /// A native adapter may discover components outside its verified report
    /// coverage. Keep the original numeric evidence but never fill these holes
    /// with an earlier fallback or a reported total from another component.
    pub fn restrict_coverage(mut self, covers_input: bool, covers_output: bool) -> Self {
        if !covers_input {
            self.input = Quantity::Unknown;
        }
        if !covers_output {
            self.output = Quantity::Unknown;
        }
        self
    }
    /// The postpaid path can use a validated provider total even where the
    /// provider did not give usable input/output components.
    pub fn with_reported_total(mut self) -> Self {
        self.usable_reported_total = self.reported.and_then(|report| report.reported_total());
        self
    }
    pub fn reported(&self) -> Option<ReportedUsage> {
        self.reported
    }
    pub fn input(&self) -> Quantity {
        self.input
    }
    pub fn output(&self) -> Quantity {
        self.output
    }
    pub fn total(&self) -> Result<Option<i64>, Error> {
        match (self.input, self.output) {
            (Quantity::Known { tokens: input, .. }, Quantity::Known { tokens: output, .. }) => {
                input.checked_add(output).map(Some).ok_or(Error::Overflow)
            }
            _ => Ok(self.usable_reported_total),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundEvidence {
    VerifiedEnvelope,
    ExactTokenizer,
    VerifiedRemoteCount,
}
/// Construction requires an adapter's explicit coverage evidence, not a price
/// or an assumption that every model has a universal byte/token ratio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReservationBound {
    input_upper: i64,
    max_total_output: i64,
    total: i64,
    evidence: BoundEvidence,
}
impl ReservationBound {
    pub fn new(
        input_upper: i64,
        max_total_output: i64,
        context_limit: i64,
        evidence: Option<BoundEvidence>,
    ) -> Result<Self, Error> {
        let evidence = evidence.ok_or(Error::GateClosed)?;
        if input_upper < 0 || max_total_output <= 0 || context_limit <= 0 {
            return Err(Error::InvalidInput);
        }
        let total = input_upper
            .checked_add(max_total_output)
            .ok_or(Error::Overflow)?;
        if total > context_limit {
            return Err(Error::ModelContextExceeded);
        }
        Ok(Self {
            input_upper,
            max_total_output,
            total,
            evidence,
        })
    }
    pub fn total(&self) -> i64 {
        self.total
    }
    pub fn input_upper(&self) -> i64 {
        self.input_upper
    }
    pub fn max_total_output(&self) -> i64 {
        self.max_total_output
    }
    pub fn evidence(&self) -> BoundEvidence {
        self.evidence
    }
}

/// Reference usage replaces only the settled subtotal of the confirmed group.
pub fn period_reference(settled: i64, covered: i64, target: i64) -> Result<i64, Error> {
    if covered < 0 || covered > settled || target < 0 {
        return Err(Error::InvalidInput);
    }
    (settled - covered)
        .checked_add(target)
        .ok_or(Error::Overflow)
}
