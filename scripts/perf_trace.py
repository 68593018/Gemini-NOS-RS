"""Diagnostic overlays applied only to git archive copies of the pinned sources."""
import shutil


def build(src, edit, compile_one):
    def patch(path, old, new):
        edit(src/"crates"/path, old, new)

    def timed(path, expr, key):
        patch(path, expr, 'let stamp = std::time::Instant::now();\n'+expr+
              '\neprintln!("TRACE '+key+'_ns={}", stamp.elapsed().as_nanos());')

    net = "network/src/"
    with (src/"crates"/net/"lib.rs").open("a") as handle:
        handle.write("""
fn mark() -> u128 {
    static T: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    T.get_or_init(std::time::Instant::now).elapsed().as_nanos()
}
""")
    rt = net+"route/mod.rs"
    patch(rt, "v.report.rib_version = version;", '''eprintln!("TRACE rib_at={} version={version}",crate::mark());
            v.report.rib_version = version;''')
    sel = net+"route/select.rs"
    timed(rt, "let (rib, decisions) = select::calculate(rows, routes);", "calculate")
    patch(rt, "let mut ops = Vec::new();", "let stamp = std::time::Instant::now(); let mut ops = Vec::new();")
    patch(rt, "let count = ops.len();", "let count = ops.len(); let diff = stamp.elapsed().as_nanos();")
    patch(rt, "self.published = rib;", '''let published = stamp.elapsed().as_nanos();
        eprintln!("TRACE diff_ns={diff} publish_ns={} delta={count}", published-diff);
        self.published = rib;''')
    patch(sel, "for route in sorted {", """let mut resolve_ns = 0;
    for route in sorted {
        let start = std::time::Instant::now();
        let resolved = resolve(route.gateway, &local, &paths);
        resolve_ns += start.elapsed().as_nanos();""")
    patch(sel, "match resolve(route.gateway, &local, &paths)", "match resolved")
    patch(sel, "    (rib, decisions)\n}", '''    eprintln!("TRACE resolve_ns={resolve_ns} paths={}",paths.len());
    (rib, decisions)
}''')
    shutil.copy2("tools/route-scale.rs", src/"tools")
    compile_one(src, "trace", "-p nos-network --example route-scale --features route", "examples/route-scale")
    for file, expr in [(rt,"rows"), (net+"forwarding/mod.rs","v")]:
        timed(file, "self.reader.with_all(|_, e| rows.push(e.clone()))?;" if expr=="rows"
              else "self.table.with_all(|_, e| v.push(e.clone()))?;", "copy")
        timed(file, "rows.sort_by_key(|e| e.destination);" if expr=="rows"
              else "v.sort_by_key(|e| e.path.destination);", "sort")
    iface = net+"interface/reconcile.rs"
    for expr, label in [("linux.links()", "links"), ("linux.addresses(None)", "addresses")]:
        patch(iface, expr+".await? {", '''{
                let stamp = std::time::Instant::now();
                let data = '''+expr+'''.await?;
                eprintln!("TRACE '''+label+'''_ns={} count={}", stamp.elapsed().as_nanos(),data.len());
                data
            } {''')
    patch(net+"interface/mod.rs", "let mut ops = Vec::new();", "let stamp = std::time::Instant::now(); let mut ops = Vec::new();")
    patch(net+"interface/mod.rs", "self.published = rows;", '''self.published = rows;
        eprintln!("TRACE table_ns={}", stamp.elapsed().as_nanos());''')
    fw = net+"forwarding/mod.rs"
    patch(fw, "let version = sub.resync(|p, e| {", '''let observed = crate::mark();
                let version = sub.resync(|p, e| {''')
    patch(fw, "let ready = sync == Sync::Ready;", '''eprintln!("TRACE observed_at={observed} version={version} snapshot_at={}",crate::mark());
                let ready = sync == Sync::Ready;''')
    patch(fw, "let mut s = Snapshot::read(l, &mut self.report.stats).await?;", '''
        let t = std::time::Instant::now();
        let mut s = Snapshot::read(l, &mut self.report.stats).await?;
        let query = t.elapsed().as_nanos();
        let data: usize = s.rows.values().map(Vec::len).sum();
        let mut writes = 0;''')
    for op in ["l.add_route(&r)", "l.delete_gateway_path(&old)"]:
        patch(fw, "match "+op+".await {", '''let stamp = std::time::Instant::now();
            let result = '''+op+'''.await;
            writes += stamp.elapsed().as_nanos();
            match result {''')
    patch(fw, "if before != self.report.stats.writes {", '''let plan = t.elapsed().as_nanos();
        if before != self.report.stats.writes {''')
    patch(fw, "let mut fib = Fib::new();", '''let checked = t.elapsed().as_nanos();
        let mut fib = Fib::new();''')
    patch(fw, "self.publish(fib)?;", '''self.publish(fib)?;
        eprintln!("TRACE query_ns={query} rows={data} plan_ns={} write_ack_ns={writes} requests={} readback_ns={} confirm_ns={} final={}",
            plan-query-writes, self.report.stats.writes-before, checked-plan,t.elapsed().as_nanos()-checked,self.published.len());''')
    patch(fw,"self.report.stats.passes += 1;",'''eprintln!("TRACE confirmed_at={} version={}",crate::mark(),self.report.version.unwrap_or_default());
        self.report.stats.passes += 1;''')
    linux = "platform/src/linux/connection.rs"
    patch(linux, "if self\n            .socket", "let stamp = std::time::Instant::now(); if self\n            .socket")
    patch(linux, "let mut result = Vec::new();", "let sent = stamp.elapsed().as_nanos(); let mut result = Vec::new();")
    patch(linux, "if !dump {\n                            return Ok(result);", '''if !dump {
                            eprintln!("TRACE send_ns={sent} ack_ns={}",stamp.elapsed().as_nanos()-sent);
                            return Ok(result);''')
    config = "platform/src/config/mod.rs"
    patch(config, "candidate: base.value.clone(),", '''candidate: {
                let stamp = std::time::Instant::now();
                let copy = base.value.clone();
                eprintln!("TRACE clone_ns={}",stamp.elapsed().as_nanos());
                copy
            },''')
    timed(config, "candidate.validate().map_err(CommitError::Invalid)?;", "validate")
    patch(config, "if self.running.send_if_modified(|current| {", '''let stamp = std::time::Instant::now();
        let mut wait = 0;
        if self.running.send_if_modified(|current| {
            wait = stamp.elapsed().as_nanos();''')
    patch(config, "            Ok(next)", '''            eprintln!("TRACE lock_ns={wait} running_ns={} version={version}",stamp.elapsed().as_nanos()-wait);
            Ok(next)''')
    save = "platform/src/config/persistence.rs"
    for expr, key in [("serde_json::to_writer(&mut body, snapshot.value()).map_err(StartupError::Json)?;", "serialize"),
                      ("file.write_all(&body)?;", "write"), ("file.sync_all()?;", "sync")]:
        timed(save, expr, key)
    patch(save,"before(Stage::DirectorySync)\n            .and_then", "let stamp = std::time::Instant::now(); before(Stage::DirectorySync)\n            .and_then")
    patch(save,"Ok(snapshot.version)",'''eprintln!("TRACE dirsync_ns={}",stamp.elapsed().as_nanos());
        Ok(snapshot.version)''')
    transport = "management/src/transport.rs"
    timed(transport, "let bytes = serde_json::to_vec(value)?;", "encode")
    patch(transport, "s.write_all(&bytes).await", '''let stamp = std::time::Instant::now();
    s.write_all(&bytes).await?;
    eprintln!("TRACE uds_write_ns={} bytes={}",stamp.elapsed().as_nanos(),bytes.len());
    Ok(())''')
    patch(transport, "serde_json::from_slice(&buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))",
          '''let stamp = std::time::Instant::now();
    let value = serde_json::from_slice(&buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    eprintln!("TRACE decode_ns={} bytes={}",stamp.elapsed().as_nanos(),buf.len());
    Ok(value)''')
    patch("management/src/session.rs","if reply.output.len() > RESPONSE / 2 {",'''eprintln!("TRACE id={} execute_ns={} business_ns={}",reply.id, reply.execute_ns,reply.query_ns);
            if reply.output.len() > RESPONSE / 2 {''')
    main = src/"products/router/src/main.rs"
    edit(main,"rt.block_on(product::run(options, start))",'''{eprintln!("TRACE runtime_us={}",start.elapsed().as_micros());rt.block_on(product::run(options, start))}''')
    compile_one(src, "trace", "-p nos-router", "nos-router")
    compile_one(src, "trace", "-p nos-management --features client --bin nos-cli", "nos-cli")
