#[cfg(test)]
mod tests {
    struct Memory(u64);
    impl probe_engine::Store for Memory {
        fn remaining(&self) -> u64 {
            self.0
        }
    }
    struct Record {
        remaining: u64,
    }
    impl probe_engine::Store for Record {
        fn remaining(&self) -> u64 {
            self.remaining
        }
    }
    #[test]
    fn two_adapters_same_contract() {
        assert_eq!(probe_engine::status(&Memory(30), 100), 30);
        assert_eq!(probe_engine::status(&Record { remaining: 30 }, 100), 30);
        assert_eq!(probe_engine::status(&Memory(200), 100), 100);
        assert_eq!(probe_engine::status(&Memory(0), 0), 0);
    }
}
