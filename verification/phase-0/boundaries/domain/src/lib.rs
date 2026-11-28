pub fn energy(remaining: u64, capacity: u64) -> u64 {
    if capacity == 0 {
        0
    } else {
        remaining.min(capacity) * 100 / capacity
    }
}
