"""Applied to the T29 diagnostic copy by probe.py."""

around(
    route,
    "pending.full |= changed || overflow;",
    "let affected = (!pending.full).then_some(&pending.affected);",
    "locate",
)
wrap(
    route,
    "let (rib, decisions) = interfaces.topology.select(routes, affected);",
    "calculate",
)
patch(
    route,
    "// Never publish",
    """eprintln!("T28 candidates {}\\nT28 prefixes {}\\nT28 full {}",decisions.len(),affected.map_or(rib.len(),BTreeSet::len),u8::from(pending.full));
                        // Never publish""",
)
text = route.read_text()
assert text.count("let mut ops = Vec::new();") == 2
for count in ["keys.len()", "self.published.len()+rib.len()"]:
    text = text.replace(
        "let mut ops = Vec::new();",
        timer("compare")
        + 'eprintln!("T28 compared {}",'
        + count
        + ");let mut ops=Vec::new();",
        1,
    )
assert text.count("self.apply(ops)") == 2
route.write_text(text.replace("self.apply(ops)", end("compare") + "self.apply(ops)"))
patch(route, "if count != 0 {", 'eprintln!("T28 published {count}"); if count != 0 {')
wrap(route, "self.writer.apply_batch(ops)?;", "publish")
