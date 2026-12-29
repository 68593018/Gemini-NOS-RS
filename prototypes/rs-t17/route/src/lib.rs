use lab_model::{InterfaceTable, RibTable};
use lab_platform::{
    Job, Platform, Result, check,
    core::WriteHandle,
    data::{Prepared, Request, Tree},
};
use tokio::sync::oneshot;

pub struct State {
    writer: WriteHandle<RibTable, Tree<u32, u64>>,
    input: Request<InterfaceTable>,
}
pub fn init(p: &mut Platform) -> Result<State> {
    p.declare("routes", "show rib")?;
    let writer = p
        .data
        .create_ordered::<RibTable>()
        .map_err(|e| format!("{e:?}"))?;
    check("init")?;
    Ok(State {
        writer,
        input: p.data.require(),
    })
}
pub fn start(mut state: State, data: &Prepared) -> Result<Job> {
    let reader = data.reader(&state.input).map_err(|e| format!("{e:?}"))?;
    let (tx, mut stop) = oneshot::channel();
    let handle = tokio::spawn(async move {
        let mut sub = reader
            .subscribe(8.try_into().unwrap())
            .map_err(|_| "subscribe")?;
        let mut last = 0;
        loop {
            tokio::select! {biased;
                _=&mut stop=>break,
                change=sub.next()=>{
                    use lab_platform::core::SubscriptionUpdate::*;
                    match change.map_err(|_|"input")?{
                        ResyncRequired=>{sub.resync(&mut |_,_|{}).map_err(|_|"sync")?;},
                        Closed=>return Err("interface closed".into()),
                        Changes{..}=>{}
                    }
                    if let Some(seq)=reader.get(&1).map_err(|_|"get")?{
                        last=seq;
                        state.writer.upsert(1,seq*2).map_err(|_|"publish")?;
                    }
                }
            }
        }
        eprintln!("route last={last}");
        Ok(())
    });
    Ok((tx, handle))
}
