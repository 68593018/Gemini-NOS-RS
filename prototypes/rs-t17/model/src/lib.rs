use nos_platform::data::TableSpec;
macro_rules! table {
    ($s:ident) => {
        pub struct $s;
        impl TableSpec for $s {
            type Key = u32;
            type Entry = u64;
            const NAME: &'static str = stringify!($s);
        }
    };
}
table!(InterfaceTable);
table!(RibTable);
table!(FibTable);
