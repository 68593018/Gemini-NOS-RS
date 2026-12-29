use lab_model::InterfaceTable;
use lab_platform::{Job, Platform, Result, check, core::WriteHandle, data::Prepared};
use tokio::sync::oneshot;
pub const LABEL: &str = "ports";

pub fn init(p: &mut Platform) -> Result<WriteHandle<InterfaceTable>> {
    p.declare("mtu", "show ports")?;
    p.data
        .create_with::<InterfaceTable, _>(std::collections::HashMap::new())
        .map_err(|e| format!("{e:?}"))
}
pub fn start(mut writer: WriteHandle<InterfaceTable>, _: &Prepared) -> Result<Job> {
    let (tx, mut stop) = oneshot::channel();
    let handle = tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_millis(10));
        let mut seq = 0u64;
        loop {
            tokio::select! {biased;
                _=&mut stop=>break,
                _=tick.tick()=>{
                    seq+=1;
                    writer.upsert(1,seq).map_err(|_|"write")?;
                    if seq==5{
                        check("exit")?;
                        assert!(check("panic").is_ok(),"injected panic");
                        if check("early").is_err(){eprintln!("injected early"); return Ok(())}
                    }
                }
            }
        }
        if check("stall").is_err() {
            std::future::pending::<()>().await;
        }
        if check("block").is_err() {
            eprintln!("blocking worker");
            tokio::task::spawn_blocking(|| std::thread::sleep(std::time::Duration::from_secs(60)))
                .await
                .unwrap();
        }
        eprintln!("interface writes={seq}");
        Ok(())
    });
    Ok((tx, handle))
}
