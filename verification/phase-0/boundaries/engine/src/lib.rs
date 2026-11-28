pub trait Store {
    fn remaining(&self) -> u64;
}
pub fn status(store: &impl Store, capacity: u64) -> u64 {
    probe_domain::energy(store.remaining(), capacity)
}
