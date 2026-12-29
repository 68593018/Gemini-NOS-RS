//! Same keys and checksums across paths. Rotate the trial order.
use lab_platform::{
    core::{SubscriptionUpdate, TableSpec},
    data::Tables,
};
use nos_platform::data as m1;
use std::{collections::HashMap, hint::black_box, num::NonZeroUsize, pin::Pin, time::Instant};
struct Rows;
impl TableSpec for Rows {
    type Key = u32;
    type Entry = Vec<u64>;
    const NAME: &'static str = "rows";
}
struct Events;
impl TableSpec for Events {
    type Key = u32;
    type Entry = u64;
    const NAME: &'static str = "events";
}

fn reader(n: u32, trial: usize) {
    let mut tables = Tables::default();
    let mut writer = tables.create_with::<Rows, _>(HashMap::new()).unwrap();
    let req = tables.require::<Rows>();
    let public = black_box(tables.prepare().unwrap().reader(&req).unwrap());
    let (mut w, direct) = m1::share_table(m1::Table::<Rows>::new());
    for i in 0..n {
        let v = vec![u64::from(i); 8];
        w.upsert(i, v.clone()).unwrap();
        writer.upsert(i, v).unwrap();
    }
    let mut expected = None;
    let mut order = ["direct", "borrow", "clone"];
    order.rotate_left(trial % 3);
    for path in order {
        let measure = |read: &dyn Fn(u32) -> u64| {
            let start = Instant::now();
            let mut sum = 0;
            for i in 0..500_000u32 {
                sum += read(black_box(i.wrapping_mul(2654435761) % n));
            }
            println!(
                "reader,{trial},{path},{n},500000,{},{sum}",
                start.elapsed().as_nanos()
            );
            sum
        };
        let sum = match path {
            "direct" => measure(&|k| direct.with_entry(&k, |v| v.unwrap()[0]).unwrap()),
            "borrow" => measure(&|k| public.with_entry(&k, |v| v.unwrap()[0]).unwrap()),
            _ => measure(&|k| black_box(public.get(&k).unwrap().unwrap())[0]),
        };
        assert_eq!(*expected.get_or_insert(sum), sum);
    }
}
type Wait<'a> =
    Pin<Box<dyn Future<Output = Result<SubscriptionUpdate<u32>, m1::Poisoned>> + Send + 'a>>;
trait BoxedWait {
    fn wait(&mut self) -> Wait<'_>;
}
impl BoxedWait for m1::Subscription<Events> {
    fn wait(&mut self) -> Wait<'_> {
        Box::pin(self.next())
    }
}
async fn subscriptions(trial: usize) {
    let mut order = ["direct", "boxed", "unboxed"];
    order.rotate_left(trial % 3);
    for path in order {
        let cap = NonZeroUsize::new(64).unwrap();
        macro_rules! run{
            ($w:ident,$sub:ident,$method:ident)=>{{
                let start=Instant::now();
                for i in 0..100_000u32{
                    $w.upsert(i%1000,i.into()).unwrap();
                    assert!(matches!($sub.$method().await,Ok(SubscriptionUpdate::Changes{keys,version}) if keys.contains(&(i%1000))&&version==u64::from(i)+1));
                }
                println!("notify,{trial},{path},1000,100000,{},100000",start.elapsed().as_nanos());
            }}
        }
        if path == "unboxed" {
            let mut d = Tables::default();
            let req = d.require::<Events>();
            let mut w = d.create_with::<Events, _>(HashMap::new()).unwrap();
            let mut sub = d
                .prepare()
                .unwrap()
                .reader(&req)
                .unwrap()
                .subscribe(cap)
                .unwrap();
            sub.resync(&mut |_, _| {}).unwrap();
            run!(w, sub, next);
        } else {
            let (mut w, r) = m1::share_table(m1::Table::<Events>::new());
            let mut sub = r.subscribe(cap).unwrap();
            sub.resync(|_, _| {}).unwrap();
            if path == "boxed" {
                let mut erased: Box<dyn BoxedWait> = black_box(Box::new(sub) as Box<dyn BoxedWait>);
                run!(w, erased, wait);
            } else {
                run!(w, sub, next);
            }
        }
    }
}
fn main() -> lab_platform::Result<()> {
    lab_platform::run(async {
        println!("case,trial,path,size,ops,ns,checksum");
        for trial in 0..7 {
            for n in [1000, 10000, 100000, 1000000] {
                reader(n, trial)
            }
            subscriptions(trial).await;
        }
        Ok(())
    })
}
