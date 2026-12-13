use oberon_front_ir::lower_module_with_metadata;

#[test]
fn checked_record_layout_accepts_more_than_legacy_1024_words() {
    // The record extent must be determined by checked byte arithmetic,
    // not the original pilot's 1024-word/4096-byte arbitrary ceiling.
    let names = (0..1025).map(|i| format!("f{i}")).collect::<Vec<_>>().join(",");
    let source = format!("MODULE Large; TYPE R = RECORD {names}: INTEGER END; VAR r: R; END Large.");
    let (_, _, layouts) = lower_module_with_metadata(&source).unwrap();
    let layout = layouts.iter().find(|r| r.declaration == "Large.R").unwrap();
    assert_eq!(layout.size_bytes, 4100);
    assert_eq!(layout.alignment_bytes, 4);
    assert_eq!(layout.fields.len(), 1025);
    assert_eq!(layout.fields.last().unwrap().offset_bytes, 4096);
}
