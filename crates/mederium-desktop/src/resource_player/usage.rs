use super::*;
use mederium_domain::resources::usage::{NormalizedUsage, Report, ReportedUsage};
/// Explicit provider statement only. The renderer supplies neither normalized
/// provenance nor a reservation bound, and this never fabricates a tokenizer.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlayerUsageEvidence {
    pub input: String,
    pub output: String,
}
impl PlayerUsageEvidence {
    pub(crate) fn normalized(self) -> Result<NormalizedUsage, Error> {
        let parse = |s: String| -> Result<i64, Error> {
            let n = s.parse::<i64>().map_err(|_| Error::InvalidInput)?;
            if n < 0 || s != n.to_string() {
                return Err(Error::InvalidInput);
            }
            Ok(n)
        };
        let input = parse(self.input)?;
        let output = parse(self.output)?;
        let total = input.checked_add(output).ok_or(Error::Overflow)?;
        NormalizedUsage::resolve(
            Report::Valid(ReportedUsage::new(
                Some(input),
                Some(output),
                None,
                None,
                Some(total),
            )?),
            None,
            None,
        )
    }
}
