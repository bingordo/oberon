//! Expression locations remain attached to recursive checked operands.
use oberon_front_ir::{Expr, Stmt};

#[test]
fn checked_expression_children_have_independent_coordinates() {
    let source = "MODULE M;\nPROCEDURE F*(n: INTEGER): INTEGER;\nBEGIN\n  RETURN n +\n    17\nEND F;\nEND M.";
    let module = oberon_front_ir::lower_module(source).unwrap();
    let Stmt::Return(expr) = &module.functions[0].body[0].kind else { panic!("return") };
    let Expr::Binary(_, left, right) = &expr.kind else { panic!("binary") };
    let coords = |offset: Option<u32>| module.source_lines.line_col(offset.unwrap()).unwrap();
    assert_eq!(coords(expr.source_offset), (4, 10));
    assert_eq!(coords(left.source_offset), (4, 10));
    assert_eq!(coords(right.source_offset), (5, 5));
}
