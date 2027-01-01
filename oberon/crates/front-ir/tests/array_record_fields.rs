//! Checked fixed INTEGER array fields in private records use exact natural
//! layout/alignment, row-major projections and explicit per-dimension bounds.
//! Unsupported aggregate or pointer array shapes stay fail-closed.
use oberon_front_ir::{
    lower_module, lower_module_with_record_objects, CheckedRecordFieldType, Expr, LocatedExpr,
    Stmt,
};

const SOURCE: &str = r#"MODULE ArrayRec;
TYPE Row = RECORD tag: BYTE; vals: ARRAY 3 OF INTEGER; flag: BOOLEAN END;
     Grid = RECORD cells: ARRAY 2, 2 OF INTEGER; tail: INTEGER END;
     Nested = RECORD head: INTEGER; inner: Row; pair: ARRAY 2 OF INTEGER END;
     Base = RECORD prefix: ARRAY 2 OF INTEGER END;
     Derived = RECORD (Base) value: INTEGER END;
VAR gr: Row; gg: Grid; gn: Nested; gb: Base; gd: Derived;
PROCEDURE Run*(n, i: INTEGER): INTEGER;
VAR lr: Row; lg: Grid; ln: Nested; ld: Derived;
BEGIN
  lr.tag := 1;
  lr.vals[0] := n;
  lr.vals[2] := n + 2;
  lr.vals[i] := n + 4;
  lr.flag := n > 0;
  gr := lr;
  lg.cells[0, 1] := gr.vals[0] + gr.vals[i];
  lg.cells[1, 0] := gr.vals[2] - gr.vals[i];
  lg.tail := n + 5;
  gg := lg;
  ln.head := n + 1;
  ln.inner := gr;
  ln.pair[0] := gg.cells[0, 1];
  ln.pair[1] := gg.tail;
  gn := ln;
  ld.prefix[0] := ln.pair[1];
  ld.prefix[1] := gg.cells[1, 0];
  ld.value := n + 9;
  gd := ld;
  gb := gd;
  RETURN gd.prefix[0] + gd.prefix[1] + gg.tail +
         gr.vals[0] + lr.vals[i] + ln.inner.vals[0]
END Run;
END ArrayRec.
"#;

fn array_field(ty: &CheckedRecordFieldType) -> (Vec<u32>, bool) {
    match ty {
        CheckedRecordFieldType::Array { element, dims } => (
            dims.clone(),
            matches!(element.as_ref(), CheckedRecordFieldType::Integer),
        ),
        other => panic!("expected checked array field, got {other:?}"),
    }
}

#[test]
fn fixed_integer_array_record_fields_have_exact_layout_offsets_and_projection() {
    let (module, exports, layouts, objects) = lower_module_with_record_objects(SOURCE).unwrap();
    assert_eq!(exports, ["Run"]);
    assert_eq!(objects.len(), 9);
    assert_eq!(
        objects.iter().map(|object| object.name.as_str()).collect::<Vec<_>>(),
        ["gr", "gg", "gn", "gb", "gd", "lr", "lg", "ln", "ld"]
    );

    let row = layouts
        .iter()
        .find(|layout| layout.declaration == "ArrayRec.Row")
        .unwrap();
    assert_eq!((row.size_bytes, row.alignment_bytes), (20, 4));
    assert_eq!(
        row.fields.iter().map(|field| field.offset_bytes).collect::<Vec<_>>(),
        [0, 4, 16]
    );
    assert!(matches!(row.fields[0].ty, CheckedRecordFieldType::Byte));
    assert_eq!(array_field(&row.fields[1].ty), (vec![3], true));
    assert!(matches!(row.fields[2].ty, CheckedRecordFieldType::Boolean));

    let grid = layouts
        .iter()
        .find(|layout| layout.declaration == "ArrayRec.Grid")
        .unwrap();
    assert_eq!((grid.size_bytes, grid.alignment_bytes), (20, 4));
    assert_eq!(
        grid.fields.iter().map(|field| field.offset_bytes).collect::<Vec<_>>(),
        [0, 16]
    );
    assert_eq!(array_field(&grid.fields[0].ty), (vec![2, 2], true));
    assert!(matches!(grid.fields[1].ty, CheckedRecordFieldType::Integer));

    let nested = layouts
        .iter()
        .find(|layout| layout.declaration == "ArrayRec.Nested")
        .unwrap();
    assert_eq!((nested.size_bytes, nested.alignment_bytes), (32, 4));
    assert_eq!(
        nested.fields.iter().map(|field| field.offset_bytes).collect::<Vec<_>>(),
        [0, 4, 24]
    );
    assert!(matches!(
        &nested.fields[1].ty,
        CheckedRecordFieldType::Record(id) if id == "ArrayRec.Row"
    ));
    assert_eq!(array_field(&nested.fields[2].ty), (vec![2], true));

    let base = layouts
        .iter()
        .find(|layout| layout.declaration == "ArrayRec.Base")
        .unwrap();
    assert_eq!((base.size_bytes, base.alignment_bytes), (8, 4));
    assert_eq!(array_field(&base.fields[0].ty), (vec![2], true));
    let derived = layouts
        .iter()
        .find(|layout| layout.declaration == "ArrayRec.Derived")
        .unwrap();
    assert_eq!(derived.base.as_deref(), Some("ArrayRec.Base"));
    assert_eq!((derived.size_bytes, derived.alignment_bytes), (12, 4));
    assert_eq!(derived.fields[0].offset_bytes, 8);
    assert!(matches!(derived.fields[0].ty, CheckedRecordFieldType::Integer));

    assert_eq!(
        module.global_arrays.iter().map(|array| array.length).collect::<Vec<_>>(),
        [5, 5, 8, 2, 3]
    );
    let run = &module.functions[0];
    assert_eq!(
        run.arrays.iter().map(|array| array.length).collect::<Vec<_>>(),
        [5, 5, 8, 3]
    );
    let body = &run.body;
    assert!(matches!(
        &body[1].kind,
        Stmt::AssignRecordArrayElement {
            array: 0,
            byte_offset: 4,
            dims,
            indices,
            ..
        } if dims == &[3] && matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(0), .. }])
    ));
    assert!(matches!(
        &body[3].kind,
        Stmt::AssignRecordArrayElement {
            array: 0,
            byte_offset: 4,
            dims,
            indices,
            ..
        } if dims == &[3] && matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Variable(1), .. }])
    ));
    assert!(matches!(
        &body[4].kind,
        Stmt::AssignBooleanRecordField { array: 0, byte_offset: 16, .. }
    ));
    assert!(matches!(
        &body[5].kind,
        Stmt::CopyRecordBytes {
            dst_array: 4,
            dst_byte_offset: 0,
            src_array: 0,
            src_byte_offset: 0,
            byte_length: 20,
            reverse: false,
        }
    ));
    assert!(matches!(
        &body[6].kind,
        Stmt::AssignRecordArrayElement {
            array: 1,
            byte_offset: 0,
            dims,
            indices,
            ..
        } if dims == &[2, 2] && matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(0), .. },
             LocatedExpr { kind: Expr::Integer(1), .. }])
    ));
    assert!(matches!(
        &body[8].kind,
        Stmt::AssignArray {
            array: 1,
            index,
            ..
        } if matches!(index, LocatedExpr { kind: Expr::Integer(4), .. })
    ));
    assert!(body.iter().any(|stmt| matches!(
        &stmt.kind,
        Stmt::AssignRecordArrayElement {
            array: 2,
            byte_offset: 24,
            dims,
            indices,
            ..
        } if dims == &[2] && matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(0), .. }])
    )));
    assert!(body.iter().any(|stmt| matches!(
        &stmt.kind,
        Stmt::AssignRecordArrayElement {
            array: 3,
            byte_offset: 0,
            dims,
            indices,
            ..
        } if dims == &[2] && matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(0), .. }])
    )));
    assert!(body.iter().any(|stmt| matches!(
        &stmt.kind,
        Stmt::CopyRecordBytes {
            dst_array: 2,
            dst_byte_offset: 4,
            src_array: 4,
            src_byte_offset: 0,
            byte_length: 20,
            reverse: false,
        }
    )));
    let Stmt::Return(result) = &body.last().unwrap().kind else {
        panic!("missing run result");
    };
    let mut reads = Vec::new();
    fn collect(expr: &LocatedExpr, reads: &mut Vec<(usize, u32, Vec<u32>)>) {
        match &expr.kind {
            Expr::RecordArrayElement { array, byte_offset, dims, indices } => {
                reads.push((*array, *byte_offset, dims.clone()));
                for index in indices {
                    collect(index, reads);
                }
            }
            Expr::Binary(_, left, right) => {
                collect(left, reads);
                collect(right, reads);
            }
            _ => {}
        }
    }
    collect(result, &mut reads);
    assert!(reads.contains(&(8, 0, vec![2])));
    assert!(reads.contains(&(4, 4, vec![3])));
    assert!(reads.contains(&(0, 4, vec![3])));
    assert!(reads.contains(&(2, 8, vec![3])));
    assert_eq!(lower_module(SOURCE).unwrap(), module);
}

#[test]
fn array_record_field_var_pointer_and_aggregate_operations_fail_closed() {
    let var_source = "MODULE ArrayVar;
        TYPE R = RECORD vals: ARRAY 2 OF INTEGER END;
        VAR r: R;
        PROCEDURE Bump(VAR n: INTEGER): INTEGER;
        BEGIN INC(n); RETURN n END Bump;
        PROCEDURE Run*(n: INTEGER): INTEGER;
        BEGIN r.vals[0] := n; RETURN Bump(r.vals[0]) END Run;
        END ArrayVar.";
    let error = lower_module(var_source).unwrap_err();
    assert!(
        error.contains("VAR record actual must select a checked INTEGER leaf"),
        "{error}"
    );

    let copy = "MODULE ArrayCopy;
        TYPE R = RECORD vals: ARRAY 2 OF INTEGER END;
        VAR a, b: R;
        BEGIN a.vals := b.vals END ArrayCopy.";
    assert!(lower_module(copy).is_err());

    let inc = "MODULE ArrayInc;
        TYPE R = RECORD vals: ARRAY 2 OF INTEGER END;
        VAR r: R;
        PROCEDURE Run*(): INTEGER;
        BEGIN r.vals[0] := 1; INC(r.vals[0]); RETURN r.vals[0] END Run;
        END ArrayInc.";
    assert!(lower_module(inc).is_err());

    for source in [
        "MODULE M; TYPE R = RECORD a: ARRAY 2 OF REAL END; VAR r: R; END M.",
        "MODULE M; TYPE R = RECORD a: ARRAY 2 OF BOOLEAN END; VAR r: R; END M.",
        "MODULE M; TYPE R = RECORD a: ARRAY 2 OF CHAR END; VAR r: R; END M.",
        "MODULE M; TYPE P = RECORD x: INTEGER END;
            R = RECORD a: ARRAY 2 OF P END; VAR r: R; END M.",
        "MODULE M; TYPE R = RECORD a: ARRAY 1025 OF INTEGER END; VAR r: R; END M.",
    ] {
        assert!(
            lower_module(source).is_err(),
            "unsupported record array shape was accepted: {source}"
        );
    }

    let pointer = "MODULE ArrayPointer;
        TYPE R = RECORD vals: ARRAY 2 OF INTEGER; other: INTEGER END;
             P = POINTER TO R;
        VAR p: P;
        PROCEDURE Run*(n: INTEGER): INTEGER;
        BEGIN NEW(p); p^.other := n; RETURN p^.other END Run;
        END ArrayPointer.";
    let module = lower_module(pointer).expect("non-array pointer field remains admitted");
    assert_eq!(module.pointer_globals[0].bytes, 12);
    let bad = pointer.replace("RETURN p^.other", "RETURN p^.vals[0]");
    let error = lower_module(&bad).unwrap_err();
    assert!(error.contains("pointer field is absent"), "{error}");
}
