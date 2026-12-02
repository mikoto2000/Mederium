//! Immutable inference input data. No reservation, settlement or send authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Purpose {
    Decision,
    Utterance,
    Summary,
    ConnectionTest,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub execution_id: String,
    pub purpose: Purpose,
    pub input: String,
    pub max_output: u32,
}
