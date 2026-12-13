//! The native projection keeps the original lexer's byte coordinates.
#[test]
fn checked_projection_retains_coordinates_across_nested_comments() {
    let source = "MODULE M;\n(* outer\n (* inner *)\n*)\nPROCEDURE F*(): INTEGER;\nBEGIN\n  RETURN 17\nEND F;\nEND M.\n";
    let module = oberon_front_ir::lower_module(source).unwrap();
    let offset = u32::try_from(source.find("RETURN").unwrap()).unwrap();
    assert_eq!(module.source_lines.line_col(offset), Some((7, 3)));
    assert_eq!(module.source_lines.line_col(offset + 7), Some((7, 10)));
    assert_eq!(module.source_lines.line_col(0), Some((1, 1)));
    assert_eq!(module.source_lines.line_col(u32::MAX), None);
}
