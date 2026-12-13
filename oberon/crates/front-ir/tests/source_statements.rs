//! Checked statement coordinates survive structured expansion without a side table.
use oberon_front_ir::Stmt;

#[test]
fn nested_and_repeated_statements_keep_original_offsets() {
    let source = "MODULE M;\nPROCEDURE F*(n: INTEGER): INTEGER;\nBEGIN\n  IF n = 0 THEN n := 1\n  ELSIF n = 1 THEN n := 2 END;\n  REPEAT\n    n := n - 1\n  UNTIL n = 0;\n  RETURN n\nEND F;\nEND M.\n";
    let module = oberon_front_ir::lower_module(source).unwrap();
    let body = &module.functions[0].body;
    let coords = |offset| module.source_lines.line_col(offset).unwrap();
    assert_eq!(coords(body[0].source_offset), (4, 6));
    let Stmt::If { then_body, else_body, .. } = &body[0].kind else { panic!("IF") };
    assert_eq!(coords(then_body[0].source_offset), (4, 17));
    assert_eq!(coords(else_body[0].source_offset), (5, 9));
    let Stmt::If { then_body, .. } = &else_body[0].kind else { panic!("ELSIF") };
    assert_eq!(coords(then_body[0].source_offset), (5, 20));
    assert_eq!(coords(body[1].source_offset), (7, 5));
    let Stmt::While { body: repeated, .. } = &body[2].kind else { panic!("REPEAT") };
    assert_eq!(repeated[0].source_offset, body[1].source_offset);
    assert_eq!(coords(body[2].source_offset), (8, 9));
    assert_eq!(coords(body[3].source_offset), (9, 3));
}
