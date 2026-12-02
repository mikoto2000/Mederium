//! Validated usage counters shared by native response contracts.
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
