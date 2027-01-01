//! Checked fixed BYTE and BOOLEAN array fields in private records use exact
//! one-byte natural layout, row-major projections and explicit per-dimension
//! bounds. Aggregate copies, VAR/pointer projections and unsupported element
//! types stay fail-closed.
use oberon_front_ir::{
    lower_module, lower_module_with_record_objects, CheckedRecordFieldType, Expr, LocatedExpr,
    Stmt,
};

const SOURCE: &str = r#"MODULE ByteBoolArrays;
TYPE Flags = RECORD tag: BYTE; bits: ARRAY 3 OF BOOLEAN; count: INTEGER END;
     Bytes = RECORD head: BYTE; data: ARRAY 2, 2 OF BYTE; tail: BOOLEAN END;
     Nested = RECORD prefix: BOOLEAN; inner: Flags; pair: ARRAY 2 OF BOOLEAN END;
     Base = RECORD flags: ARRAY 2 OF BOOLEAN; code: ARRAY 2 OF BYTE END;
     Derived = RECORD (Base) value: INTEGER END;
VAR gf: Flags; gb: Bytes; gn: Nested; gbase: Base; gd: Derived;
PROCEDURE Run*(n, i: INTEGER): INTEGER;
VAR lf: Flags; lb: Bytes; ln: Nested; ld: Derived;
BEGIN
  lf.tag := 5;
  lf.bits[0] := n > 0;
  lf.bits[2] := ~lf.bits[0];
  lf.count := n;
  gf := lf;
  lb.head := 7;
  lb.data[0, 1] := n;
  lb.data[i, 0] := n + 1;
  lb.tail := gf.bits[0];
  gb := lb;
  ln.prefix := gb.tail;
  ln.inner := gf;
  ln.pair[0] := gf.bits[2];
  ln.pair[1] := gb.tail;
  gn := ln;
  ld.flags[0] := ln.prefix;
  ld.flags[1] := ln.inner.bits[0];
  ld.code[0] := gb.head;
  ld.code[1] := gb.data[0, 1];
  ld.value := n + 9;
  gd := ld;
  gbase := gd;
  IF ln.pair[0] THEN RETURN 1 END;
  RETURN gb.data[0, 1] + gd.code[1] + gd.value
END Run;
END ByteBoolArrays.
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
fn byte_and_boolean_array_record_fields_have_exact_layout_and_projection() {
    let (module, exports, layouts, objects) = lower_module_with_record_objects(SOURCE).unwrap();
    assert_eq!(exports, ["Run"]);
    assert_eq!(objects.len(), 9);

    let flags = layouts
        .iter()
        .find(|layout| layout.declaration == "ByteBoolArrays.Flags")
        .unwrap();
    assert_eq!((flags.size_bytes, flags.alignment_bytes), (8, 4));
    assert_eq!(
        flags
            .fields
            .iter()
            .map(|field| field.offset_bytes)
            .collect::<Vec<_>>(),
        [0, 1, 4]
    );
    assert!(matches!(flags.fields[0].ty, CheckedRecordFieldType::Byte));
    assert_eq!(array_element(&flags.fields[1].ty), (vec![3], "BOOLEAN"));
    assert!(matches!(
        flags.fields[2].ty,
        CheckedRecordFieldType::Integer
    ));

    let bytes = layouts
        .iter()
        .find(|layout| layout.declaration == "ByteBoolArrays.Bytes")
        .unwrap();
    assert_eq!((bytes.size_bytes, bytes.alignment_bytes), (6, 1));
    assert_eq!(
        bytes
            .fields
            .iter()
            .map(|field| field.offset_bytes)
            .collect::<Vec<_>>(),
        [0, 1, 5]
    );
    assert!(matches!(bytes.fields[0].ty, CheckedRecordFieldType::Byte));
    assert_eq!(array_element(&bytes.fields[1].ty), (vec![2, 2], "BYTE"));
    assert!(matches!(
        bytes.fields[2].ty,
        CheckedRecordFieldType::Boolean
    ));

    let nested = layouts
        .iter()
        .find(|layout| layout.declaration == "ByteBoolArrays.Nested")
        .unwrap();
    assert_eq!((nested.size_bytes, nested.alignment_bytes), (16, 4));
    assert_eq!(
        nested
            .fields
            .iter()
            .map(|field| field.offset_bytes)
            .collect::<Vec<_>>(),
        [0, 4, 12]
    );
    assert!(matches!(
        nested.fields[0].ty,
        CheckedRecordFieldType::Boolean
    ));
    assert!(matches!(
        &nested.fields[1].ty,
        CheckedRecordFieldType::Record(id) if id == "ByteBoolArrays.Flags"
    ));
    assert_eq!(array_element(&nested.fields[2].ty), (vec![2], "BOOLEAN"));

    let base = layouts
        .iter()
        .find(|layout| layout.declaration == "ByteBoolArrays.Base")
        .unwrap();
    assert_eq!((base.size_bytes, base.alignment_bytes), (4, 1));
    assert_eq!(array_element(&base.fields[0].ty), (vec![2], "BOOLEAN"));
    assert_eq!(array_element(&base.fields[1].ty), (vec![2], "BYTE"));

    let derived = layouts
        .iter()
        .find(|layout| layout.declaration == "ByteBoolArrays.Derived")
        .unwrap();
    assert_eq!(derived.base.as_deref(), Some("ByteBoolArrays.Base"));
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
        [2, 2, 4, 1, 2]
    );
    let run = &module.functions[0];
    assert_eq!(
        run.arrays
            .iter()
            .map(|array| array.length)
            .collect::<Vec<_>>(),
        [2, 2, 4, 2]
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
        Stmt::AssignRecordBooleanArrayElement {
            array: 0,
            byte_offset: 1,
            dims,
            indices,
            ..
        } if dims == &[3] && matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(0), .. }])
    ));
    assert!(matches!(
        &body[3].kind,
        Stmt::AssignRecordField {
            array: 0,
            byte_offset: 4,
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
            byte_length: 8,
            reverse: false,
        }
    ));
    assert!(matches!(
        &body[6].kind,
        Stmt::AssignRecordByteArrayElement {
            array: 1,
            byte_offset: 1,
            dims,
            indices,
            ..
        } if dims == &[2, 2] && matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(0), .. },
             LocatedExpr { kind: Expr::Integer(1), .. }])
    ));
    assert!(matches!(
        &body[7].kind,
        Stmt::AssignRecordByteArrayElement {
            array: 1,
            byte_offset: 1,
            dims,
            indices,
            ..
        } if dims == &[2, 2] && matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Variable(1), .. },
             LocatedExpr { kind: Expr::Integer(0), .. }])
    ));
    assert!(matches!(
        &body[8].kind,
        Stmt::AssignBooleanRecordField {
            array: 1,
            byte_offset: 5,
            value: LocatedExpr {
                kind: Expr::RecordBooleanArrayElement {
                    array: 4,
                    byte_offset: 1,
                    dims,
                    indices,
                },
                ..
            },
        } if dims == &[3] && matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(0), .. }])
    ));
    assert!(matches!(
        &body[9].kind,
        Stmt::CopyRecordBytes {
            dst_array: 5,
            dst_byte_offset: 0,
            src_array: 1,
            src_byte_offset: 0,
            byte_length: 6,
            reverse: false,
        }
    ));
    assert!(matches!(
        &body[11].kind,
        Stmt::CopyRecordBytes {
            dst_array: 2,
            dst_byte_offset: 4,
            src_array: 4,
            src_byte_offset: 0,
            byte_length: 8,
            reverse: false,
        }
    ));
    assert!(matches!(
        &body[15].kind,
        Stmt::AssignRecordBooleanArrayElement {
            array: 3,
            byte_offset: 0,
            dims,
            indices,
            ..
        } if dims == &[2] && matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(0), .. }])
    ));
    assert!(matches!(
        &body[17].kind,
        Stmt::AssignRecordByteArrayElement {
            array: 3,
            byte_offset: 2,
            dims,
            indices,
            ..
        } if dims == &[2] && matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(0), .. }])
    ));
    assert!(matches!(
        &body[18].kind,
        Stmt::AssignRecordByteArrayElement {
            array: 3,
            byte_offset: 2,
            dims,
            indices,
            value: LocatedExpr {
                kind: Expr::RecordByteArrayElement {
                    array: 5,
                    byte_offset: 1,
                    dims: value_dims,
                    indices: value_indices,
                },
                ..
            },
        } if dims == &[2] && value_dims == &[2, 2] && matches!(indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(1), .. }]) &&
            matches!(value_indices.as_slice(),
            [LocatedExpr { kind: Expr::Integer(0), .. },
             LocatedExpr { kind: Expr::Integer(1), .. }])
    ));
    assert!(matches!(
        &body[20].kind,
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
        &body[21].kind,
        Stmt::CopyRecordBytes {
            dst_array: 7,
            dst_byte_offset: 0,
            src_array: 8,
            src_byte_offset: 0,
            byte_length: 4,
            reverse: false,
        }
    ));
    assert_eq!(lower_module(SOURCE).unwrap(), module);
}

#[test]
fn byte_and_boolean_array_reads_project_to_distinct_leaf_expressions() {
    let source = "MODULE ReadArrays;
        TYPE R = RECORD flags: ARRAY 3 OF BOOLEAN; data: ARRAY 2 OF BYTE END;
        VAR r: R;
        PROCEDURE Check*(n: INTEGER): INTEGER;
        BEGIN
            r.flags[1] := n > 2;
            r.data[0] := 9;
            IF r.flags[1] THEN
                IF r.data[0] = 9 THEN RETURN 1 END
            END;
            RETURN 0
        END Check;
        END ReadArrays.";
    let (module, _, _, _) = lower_module_with_record_objects(source).unwrap();
    fn contains(expr: &LocatedExpr, boolean: bool) -> bool {
        match &expr.kind {
            Expr::RecordBooleanArrayElement { .. } => boolean,
            Expr::RecordByteArrayElement { .. } => !boolean,
            Expr::Binary(_, left, right) => contains(left, boolean) || contains(right, boolean),
            Expr::Not(inner) => contains(inner, boolean),
            _ => false,
        }
    }
    fn body_contains(stmts: &[oberon_front_ir::LocatedStmt], boolean: bool) -> bool {
        stmts.iter().any(|stmt| match &stmt.kind {
            Stmt::If {
                condition,
                then_body,
                else_body,
            } => {
                contains(condition, boolean)
                    || body_contains(then_body, boolean)
                    || body_contains(else_body, boolean)
            }
            Stmt::While { condition, body } => {
                contains(condition, boolean) || body_contains(body, boolean)
            }
            Stmt::Assign { value, .. }
            | Stmt::AssignBooleanRecordField { value, .. }
            | Stmt::AssignCharRecordField { value, .. }
            | Stmt::AssignRecordField { value, .. }
            | Stmt::AssignArray { value, .. }
            | Stmt::AssignMultiArray { value, .. }
            | Stmt::AssignRecordArrayElement { value, .. }
            | Stmt::AssignRecordByteArrayElement { value, .. }
            | Stmt::AssignRecordBooleanArrayElement { value, .. }
            | Stmt::Return(value)
            | Stmt::Call(value) => contains(value, boolean),
            _ => false,
        })
    }
    let body = &module.functions[0].body;
    assert!(body_contains(body, true), "missing BOOLEAN array read");
    assert!(body_contains(body, false), "missing BYTE array read");
}

#[test]
fn unsupported_byte_boolean_array_shapes_fail_closed() {
    let var_boolean = "MODULE BoolArrayVar;
        TYPE R = RECORD flags: ARRAY 2 OF BOOLEAN END;
        VAR r: R;
        PROCEDURE Swap(VAR b: BOOLEAN): INTEGER;
        BEGIN b := ~b; RETURN 1 END Swap;
        PROCEDURE Run*(): INTEGER;
        BEGIN r.flags[0] := r.flags[1]; RETURN Swap(r.flags[0]) END Run;
        END BoolArrayVar.";
    let error = lower_module(var_boolean).unwrap_err();
    assert!(
        error.contains("VAR record actual must select a checked INTEGER leaf"),
        "{error}"
    );

    let var_byte = "MODULE ByteArrayVar;
        TYPE R = RECORD data: ARRAY 2 OF BYTE END;
        VAR r: R;
        PROCEDURE Swap(VAR b: BYTE): INTEGER;
        BEGIN b := b + 1; RETURN 1 END Swap;
        PROCEDURE Run*(): INTEGER;
        BEGIN r.data[0] := 1; RETURN Swap(r.data[0]) END Run;
        END ByteArrayVar.";
    assert!(lower_module(var_byte).is_err());

    let copy = "MODULE ByteArrayCopy;
        TYPE R = RECORD data: ARRAY 2 OF BYTE END;
        VAR a, b: R;
        BEGIN a.data := b.data END ByteArrayCopy.";
    assert!(lower_module(copy).is_err());

    let pointer = "MODULE ByteArrayPointer;
        TYPE R = RECORD data: ARRAY 2 OF BYTE; other: INTEGER END;
             P = POINTER TO R;
        VAR p: P;
        PROCEDURE Run*(n: INTEGER): INTEGER;
        BEGIN NEW(p); p^.other := n; RETURN p^.other END Run;
        END ByteArrayPointer.";
    let module = lower_module(pointer).expect("non-array pointer field remains admitted");
    assert_eq!(module.pointer_globals[0].bytes, 8);
    let bad = pointer.replace("RETURN p^.other", "RETURN p^.data[0]");
    assert!(lower_module(&bad).is_err());

    for source in [
        "MODULE M; TYPE R = RECORD a: ARRAY 2 OF CHAR END; VAR r: R; END M.",
        "MODULE M; TYPE R = RECORD a: ARRAY 2 OF REAL END; VAR r: R; END M.",
        "MODULE M; TYPE P = RECORD x: INTEGER END;
            R = RECORD a: ARRAY 2 OF P END; VAR r: R; END M.",
        "MODULE M; TYPE R = RECORD a: ARRAY 2, 2, 2, 2 OF BYTE END; VAR r: R; END M.",
        "MODULE M; TYPE R = RECORD a: ARRAY 1025 OF BOOLEAN END; VAR r: R; END M.",
    ] {
        assert!(
            lower_module(source).is_err(),
            "unsupported array field shape was accepted: {source}"
        );
    }
}
