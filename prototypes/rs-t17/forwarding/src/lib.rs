use lab_model::{FibTable, RibTable};
use lab_platform::{
    Job, Platform, Result, check,
    core::WriteHandle,
    data::{Prepared, Request},
};
use tokio::sync::oneshot;
type State = (WriteHandle<FibTable>, Request<RibTable>);
pub fn init(p: &mut Platform) -> Result<State> {
    p.declare("install", "show fib")?;
    Ok((
        p.data
            .create_with::<FibTable, _>(std::collections::HashMap::new())
            .map_err(|e| format!("{e:?}"))?,
        p.data.require(),
    ))
}
pub fn start((mut writer, req): State, data: &Prepared) -> Result<Job> {
    check("start")?;
    let reader = data.reader(&req).map_err(|e| format!("{e:?}"))?;
    let (tx, mut stop) = oneshot::channel();
    let handle = tokio::spawn(async move {
        let mut sub = reader
            .subscribe(8.try_into().unwrap())
            .map_err(|_| "subscribe")?;
        let (mut last, mut writes) = (0, 0u64);
        loop {
            tokio::select! {biased;
                _=&mut stop=>break,
                change=sub.next()=>{
                    use lab_platform::core::SubscriptionUpdate::*;
                    match change.map_err(|_|"input")? {
                        Closed=>return Err("rib closed".into()),
                        ResyncRequired=>{sub.resync(&mut |_,_|{}).map_err(|_|"resync")?;},
                        Changes{..}=>{}
                    }
                    if let Some(value)=reader.get(&1).map_err(|_|"get")?{
                        if value<last || value%2!=0{return Err("invalid derived state".into())}
                        last=value;
                        writes+=1;
                        writer.upsert(1,value+1).map_err(|_|"install")?;
                        if writes==1||writes.is_multiple_of(1000){eprintln!("fib writes={writes} seq={} value={}",value/2,value+1);}
                    }
                }
            }
        }
        eprintln!("forwarding writes={writes} last={last}");
        Ok(())
    });
    Ok((tx, handle))
}
