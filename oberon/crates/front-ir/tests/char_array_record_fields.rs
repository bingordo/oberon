//! Checked fixed CHAR array fields in private records use exact one-byte
//! natural layout, row-major projections and explicit per-dimension bounds.
//! Aggregate copies, VAR/pointer projections and unsupported element types
//! stay fail-closed.
use oberon_front_ir::{
    lower_module, lower_module_with_record_objects, CheckedRecordFieldType, Expr, LocatedExpr,
    Stmt,
};

const SOURCE: &str = r#"MODULE CharArrays;
CONST A = "A"; Z = 0FFX; Nul = 0X;
TYPE Line = RECORD tag: BYTE; text: ARRAY 4 OF CHAR; count: INTEGER END;
     Grid = RECORD rows: ARRAY 2, 2 OF CHAR; last: CHAR END;
     Nested = RECORD head: CHAR; inner: Line; tail: ARRAY 2 OF CHAR END;
     Base = RECORD prefix: ARRAY 2 OF CHAR END;
     Derived = RECORD (Base) value: INTEGER END;
VAR gl: Line; gg: Grid; gn: Nested; gb: Base; gd: Derived;
PROCEDURE Run*(n, i: INTEGER): INTEGER;
VAR ll: Line; lg: Grid; ln: Nested; ld: Derived;
BEGIN
  ll.tag := 7;
  ll.text[0] := A;
  ll.text[i] := Z;
  ll.count := n;
  gl := ll;
  lg.rows[0, 1] := gl.text[0];
  lg.rows[i, 0] := Z;
  lg.last := Nul;
  gg := lg;
  ln.head := gg.rows[0, 1];
  ln.inner := gl;
  ln.tail[0] := gl.text[i];
  ln.tail[1] := ln.head;
  gn := ln;
  ld.prefix[0] := ln.head;
  ld.prefix[1] := gn.tail[1];
  ld.value := n + 9;
  gd := ld;
  gb := gd;
  IF (ln.tail[0] = A) & (gd.prefix[1] = Z) THEN RETURN 1 END;
  RETURN 0
END Run;
END CharArrays.
"#;

fn array_element(element: &CheckedRecordFieldType) -> (Vec<u32>, &'static str) {
    match element {
        CheckedRecordFieldType::Array { element, dims } => (
            dims.clone(),
            match element.as_ref() {
                CheckedRecordFieldType::Integer => "INTEGER",
                CheckedRecordFieldType::Byte => "BYTE",
                CheckedRecordFieldType::Boolean => "BOOLEAN",
                CheckedRecordFieldType::Char => "CHAR",
                other => panic!("unexpected record array element: {other:?}"),
            },
        ),
        other => panic!("expected checked array field, got {other:?}"),
    }
}

#[test]
fn char_array_record_fields_have_exact_layout_and_projection() {
    let (module, exports, layouts, objects) = lower_module_with_record_objects(SOURCE).unwrap();
    assert_eq!(exports, ["Run"]);
    assert_eq!(objects.len(), 9);

    let line = layouts
        .iter()
        .find(|layout| layout.declaration == "CharArrays.Line")
        .unwrap();
    assert_eq!((line.size_bytes, line.alignment_bytes), (12, 4));
    assert_eq!(
        line.fields
            .iter()
            .map(|field| field.offset_bytes)
            .collect::<Vec<_>>(),
        [0, 1, 8]
    );
    assert!(matches!(line.fields[0].ty, CheckedRecordFieldType::Byte));
    assert_eq!(array_element(&line.fields[1].ty), (vec![4], "CHAR"));
    assert!(matches!(
        line.fields[2].ty,
        CheckedRecordFieldType::Integer
    ));

    let grid = layouts
        .iter()
        .find(|layout| layout.declaration == "CharArrays.Grid")
        .unwrap();
    assert_eq!((grid.size_bytes, grid.alignment_bytes), (5, 1));
    assert_eq!(
        grid.fields
            .iter()
            .map(|field| field.offset_bytes)
            .collect::<Vec<_>>(),
        [0, 4]
    );
    assert_eq!(array_element(&grid.fields[0].ty), (vec![2, 2], "CHAR"));
    assert!(matches!(grid.fields[1].ty, CheckedRecordFieldType::Char));

    let nested = layouts
        .iter()
        .find(|layout| layout.declaration == "CharArrays.Nested")
        .unwrap();
    assert_eq!((nested.size_bytes, nested.alignment_bytes), (20, 4));
    assert_eq!(
        nested
            .fields
            .iter()
            .map(|field| field.offset_bytes)
            .collect::<Vec<_>>(),
        [0, 4, 16]
    );
    assert!(matches!(
        nested.fields[0].ty,
        CheckedRecordFieldType::Char
    ));
    assert!(matches!(
        &nested.fields[1].ty,
        CheckedRecordFieldType::Record(id) if id == "CharArrays.Line"
    ));
    assert_eq!(array_element(&nested.fields[2].ty), (vec![2], "CHAR"));

    let base = layouts
        .iter()
        .find(|layout| layout.declaration == "CharArrays.Base")
        .unwrap();
    assert_eq!((base.size_bytes, base.alignment_bytes), (2, 1));
    assert_eq!(array_element(&base.fields[0].ty), (vec![2], "CHAR"));

    let derived = layouts
        .iter()
        .find(|layout| layout.declaration == "CharArrays.Derived")
        .unwrap();
    assert_eq!(derived.base.as_deref(), Some("CharArrays.Base"));
    assert_eq!((derived.size_bytes, derived.alignment_bytes), (8, 4));
    assert_eq!(derived.fields[0].offset_bytes, 4);
    assert!(matches!(
        derived.fields[0].ty,
        CheckedRecordFieldType::Integer
    ));

    assert_eq!(
        module
            .global_arrays
            .iter()
            .map(|array| array.length)
            .collect::<Vec<_>>(),
        [3, 2, 5, 1, 2]
    );
    let run = &module.functions[0];
    assert_eq!(
        run.arrays
            .iter()
            .map(|array| array.length)
            .collect::<Vec<_>>(),
        [3, 2, 5, 2]
    );
    let body = &run.body;
    assert!(matches!(
        &body[0].kind,
        Stmt::AssignRecordField {
            array: 0,
            byte_offset: 0,
            bits: 8,
            ..
        }
    ));
    assert!(matches!(
        &body[1].kind,
        Stmt::AssignRecordCharArrayElement {
            array: 0,
            byte_offset: 1,
            dims,
            indices,
            value: LocatedExpr {
                kind: Expr::Char(0x41),
                ..
            },
        } if dims == &[4] && matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(0), .. }])
    ));
    assert!(matches!(
        &body[2].kind,
        Stmt::AssignRecordCharArrayElement {
            array: 0,
            byte_offset: 1,
            dims,
            indices,
            value: LocatedExpr {
                kind: Expr::Char(0xFF),
                ..
            },
        } if dims == &[4] && matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Variable(1), .. }])
    ));
    assert!(matches!(
        &body[3].kind,
        Stmt::AssignRecordField {
            array: 0,
            byte_offset: 8,
            bits: 32,
            ..
        }
    ));
    assert!(matches!(
        &body[4].kind,
        Stmt::CopyRecordBytes {
            dst_array: 4,
            dst_byte_offset: 0,
            src_array: 0,
            src_byte_offset: 0,
            byte_length: 12,
            reverse: false,
        }
    ));
    assert!(matches!(
        &body[5].kind,
        Stmt::AssignRecordCharArrayElement {
            array: 1,
            byte_offset: 0,
            dims,
            indices,
            value: LocatedExpr {
                kind: Expr::RecordCharArrayElement {
                    array: 4,
                    byte_offset: 1,
                    dims: value_dims,
                    indices: value_indices,
                },
                ..
            },
        } if dims == &[2, 2] && value_dims == &[4] &&
            matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(0), .. },
             LocatedExpr { kind: Expr::Integer(1), .. }]) &&
            matches!(value_indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(0), .. }])
    ));
    assert!(matches!(
        &body[7].kind,
        Stmt::AssignCharRecordField {
            array: 1,
            byte_offset: 4,
            value: LocatedExpr {
                kind: Expr::Char(0),
                ..
            },
        }
    ));
    assert!(matches!(
        &body[8].kind,
        Stmt::CopyRecordBytes {
            dst_array: 5,
            dst_byte_offset: 0,
            src_array: 1,
            src_byte_offset: 0,
            byte_length: 5,
            reverse: false,
        }
    ));
    assert!(matches!(
        &body[10].kind,
        Stmt::CopyRecordBytes {
            dst_array: 2,
            dst_byte_offset: 4,
            src_array: 4,
            src_byte_offset: 0,
            byte_length: 12,
            reverse: false,
        }
    ));
    assert!(matches!(
        &body[11].kind,
        Stmt::AssignRecordCharArrayElement {
            array: 2,
            byte_offset: 16,
            dims,
            indices,
            value: LocatedExpr {
                kind: Expr::RecordCharArrayElement {
                    array: 4,
                    byte_offset: 1,
                    dims: value_dims,
                    indices: value_indices,
                },
                ..
            },
        } if dims == &[2] && value_dims == &[4] &&
            matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(0), .. }]) &&
            matches!(value_indices.as_slice(),
            [LocatedExpr { kind: Expr::Variable(1), .. }])
    ));
    assert!(matches!(
        &body[12].kind,
        Stmt::AssignRecordCharArrayElement {
            array: 2,
            byte_offset: 16,
            dims,
            indices,
            value: LocatedExpr {
                kind: Expr::CharRecordField {
                    array: 2,
                    byte_offset: 0,
                },
                ..
            },
        } if dims == &[2] && matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(1), .. }])
    ));
    assert!(matches!(
        &body[13].kind,
        Stmt::CopyRecordBytes {
            dst_array: 6,
            dst_byte_offset: 0,
            src_array: 2,
            src_byte_offset: 0,
            byte_length: 20,
            reverse: false,
        }
    ));
    assert!(matches!(
        &body[14].kind,
        Stmt::AssignRecordCharArrayElement {
            array: 3,
            byte_offset: 0,
            dims,
            indices,
            value: LocatedExpr {
                kind: Expr::CharRecordField {
                    array: 2,
                    byte_offset: 0,
                },
                ..
            },
        } if dims == &[2] && matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(0), .. }])
    ));
    assert!(matches!(
        &body[15].kind,
        Stmt::AssignRecordCharArrayElement {
            array: 3,
            byte_offset: 0,
            dims,
            indices,
            value: LocatedExpr {
                kind: Expr::RecordCharArrayElement {
                    array: 6,
                    byte_offset: 16,
                    dims: value_dims,
                    indices: value_indices,
                },
                ..
            },
        } if dims == &[2] && value_dims == &[2] &&
            matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(1), .. }]) &&
            matches!(value_indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(1), .. }])
    ));
    assert!(matches!(
        &body[17].kind,
        Stmt::CopyRecordBytes {
            dst_array: 8,
            dst_byte_offset: 0,
            src_array: 3,
            src_byte_offset: 0,
            byte_length: 8,
            reverse: false,
        }
    ));
    assert!(matches!(
        &body[18].kind,
        Stmt::CopyRecordBytes {
            dst_array: 7,
            dst_byte_offset: 0,
            src_array: 8,
            src_byte_offset: 0,
            byte_length: 2,
            reverse: false,
        }
    ));
    assert_eq!(lower_module(SOURCE).unwrap(), module);
}

#[test]
fn char_array_reads_project_to_char_expressions_only() {
    let source = "MODULE ReadChars;
        TYPE R = RECORD text: ARRAY 2 OF CHAR; code: CHAR END;
        VAR r: R;
        PROCEDURE Check*(n: INTEGER): INTEGER;
        BEGIN
            r.text[0] := \"A\";
            r.text[1] := 0FFX;
            r.code := r.text[0];
            IF (r.text[1] = 0FFX) & (r.code < 7FX) THEN RETURN 1 END;
            r.code := r.text[n];
            RETURN 0
        END Check;
        END ReadChars.";
    let (module, _, _, _) = lower_module_with_record_objects(source).unwrap();
    fn contains(expr: &LocatedExpr) -> bool {
        match &expr.kind {
            Expr::RecordCharArrayElement { .. } => true,
            Expr::Binary(_, left, right) => contains(left) || contains(right),
            Expr::Not(inner) => contains(inner),
            _ => false,
        }
    }
    fn body_contains(stmts: &[oberon_front_ir::LocatedStmt]) -> bool {
        stmts.iter().any(|stmt| match &stmt.kind {
            Stmt::If {
                condition,
                then_body,
                else_body,
            } => {
                contains(condition)
                    || body_contains(then_body)
                    || body_contains(else_body)
            }
            Stmt::While { condition, body } => {
                contains(condition) || body_contains(body)
            }
            Stmt::AssignCharRecordField { value, .. }
            | Stmt::AssignRecordCharArrayElement { value, .. }
            | Stmt::Return(value)
            | Stmt::Call(value) => contains(value),
            _ => false,
        })
    }
    let body = &module.functions[0].body;
    assert!(matches!(
        &body[0].kind,
        Stmt::AssignRecordCharArrayElement { .. }
    ));
    assert!(matches!(
        &body[2].kind,
        Stmt::AssignCharRecordField {
            value: LocatedExpr {
                kind: Expr::RecordCharArrayElement { .. },
                ..
            },
            ..
        }
    ));
    assert!(body_contains(body), "missing CHAR array read");
}

#[test]
fn unsupported_char_array_shapes_fail_closed() {
    let var_formal = "MODULE CharArrayVar;
        TYPE R = RECORD text: ARRAY 2 OF CHAR END;
        VAR r: R;
        PROCEDURE Swap(VAR c: CHAR): INTEGER;
        BEGIN c := \"B\"; RETURN 1 END Swap;
        PROCEDURE Run*(): INTEGER;
        BEGIN r.text[0] := \"A\"; RETURN Swap(r.text[0]) END Run;
        END CharArrayVar.";
    assert!(lower_module(var_formal).is_err());

    let copy = "MODULE CharArrayCopy;
        TYPE R = RECORD text: ARRAY 2 OF CHAR END;
        VAR a, b: R;
        BEGIN a.text := b.text END CharArrayCopy.";
    assert!(lower_module(copy).is_err());

    let inc = "MODULE CharArrayInc;
        TYPE R = RECORD text: ARRAY 2 OF CHAR END;
        VAR r: R;
        PROCEDURE Run*(): INTEGER;
        BEGIN r.text[0] := \"A\"; INC(r.text[0]); RETURN 0 END Run;
        END CharArrayInc.";
    assert!(lower_module(inc).is_err());

    let pointer = "MODULE CharArrayPointer;
        TYPE R = RECORD text: ARRAY 2 OF CHAR; other: INTEGER END;
             P = POINTER TO R;
        VAR p: P;
        PROCEDURE Run*(n: INTEGER): INTEGER;
        BEGIN NEW(p); p^.other := n; RETURN p^.other END Run;
        END CharArrayPointer.";
    let module = lower_module(pointer).expect("non-array pointer field remains admitted");
    assert_eq!(module.pointer_globals[0].bytes, 8);
    let bad = pointer.replace("RETURN p^.other", "RETURN p^.text[0]");
    assert!(lower_module(&bad).is_err());

    for source in [
        "MODULE M; TYPE R = RECORD a: ARRAY 2 OF REAL END; VAR r: R; END M.",
        "MODULE M; TYPE P = RECORD x: INTEGER END;
            R = RECORD a: ARRAY 2 OF P END; VAR r: R; END M.",
        "MODULE M; TYPE R = RECORD a: ARRAY 2, 2, 2, 2 OF CHAR END; VAR r: R; END M.",
        "MODULE M; TYPE R = RECORD a: ARRAY 1025 OF CHAR END; VAR r: R; END M.",
        "MODULE M; TYPE R = RECORD a: ARRAY 2 OF CHAR END; VAR r*: R; END M.",
        "MODULE M; TYPE R* = RECORD a: ARRAY 2 OF CHAR END; VAR r: R; END M.",
        "MODULE M; TYPE R = RECORD a: ARRAY 2 OF CHAR END; VAR r: R;
            BEGIN r.a[0] := 65 END M.",
        "MODULE M; TYPE R = RECORD a: ARRAY 2 OF CHAR END; VAR r: R;
            PROCEDURE Run*(): INTEGER; VAR x: INTEGER;
            BEGIN x := r.a[0]; RETURN x END Run;
            END M.",
        "MODULE M; TYPE R = RECORD a: ARRAY 2 OF CHAR END; VAR r: R;
            PROCEDURE Run*(): INTEGER;
            BEGIN r.a[0] := \"A\"; RETURN ORD(r.a[0]) END Run;
            END M.",
    ] {
        assert!(
            lower_module(source).is_err(),
            "unsupported CHAR array field form was accepted: {source}"
        );
    }
}
