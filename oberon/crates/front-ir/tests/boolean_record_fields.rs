//! Checked BOOLEAN private record fields use verified one-byte layout
//! offsets and dedicated BOOLEAN leaf operations. Pointer/VAR/aggregate
//! ABI projections that have not been admitted must remain rejected.
use oberon_front_ir::{
    lower_module, lower_module_with_record_objects, CheckedRecordFieldType, Expr, LocatedExpr, Stmt,
};

const SOURCE: &str = r#"MODULE BoolRec;
TYPE Flags = RECORD ready: BOOLEAN; count: INTEGER; done: BOOLEAN END;
     Nested = RECORD head: BOOLEAN; inner: Flags; tail: BYTE END;
VAR g: Flags;
PROCEDURE Run*(n: INTEGER): INTEGER;
VAR l: Flags; o: Nested; b: BOOLEAN;
BEGIN
  l.ready := n > 0;
  l.count := n;
  l.done := ~l.ready;
  g := l;
  b := g.ready & (g.count > 2);
  o.head := b;
  o.inner := g;
  o.tail := 7;
  g := o.inner;
  RETURN g.count
END Run;
END BoolRec.
"#;

#[test]
fn boolean_record_fields_have_checked_one_byte_layout_and_operations() {
    let (module, exports, layouts, objects) = lower_module_with_record_objects(SOURCE).unwrap();
    assert_eq!(exports, ["Run"]);
    let flags = layouts
        .iter()
        .find(|layout| layout.declaration == "BoolRec.Flags")
        .unwrap();
    assert_eq!((flags.size_bytes, flags.alignment_bytes), (12, 4));
    assert_eq!(
        flags
            .fields
            .iter()
            .map(|f| f.offset_bytes)
            .collect::<Vec<_>>(),
        [0, 4, 8]
    );
    assert!(matches!(
        flags.fields[0].ty,
        CheckedRecordFieldType::Boolean
    ));
    assert!(matches!(
        flags.fields[1].ty,
        CheckedRecordFieldType::Integer
    ));
    assert!(matches!(
        flags.fields[2].ty,
        CheckedRecordFieldType::Boolean
    ));
    let nested = layouts
        .iter()
        .find(|layout| layout.declaration == "BoolRec.Nested")
        .unwrap();
    assert_eq!((nested.size_bytes, nested.alignment_bytes), (20, 4));
    assert_eq!(
        nested
            .fields
            .iter()
            .map(|f| f.offset_bytes)
            .collect::<Vec<_>>(),
        [0, 4, 16]
    );
    assert!(matches!(
        nested.fields[0].ty,
        CheckedRecordFieldType::Boolean
    ));
    assert!(matches!(
        &nested.fields[1].ty,
        CheckedRecordFieldType::Record(id) if id == "BoolRec.Flags"
    ));
    assert!(matches!(nested.fields[2].ty, CheckedRecordFieldType::Byte));
    assert_eq!(module.global_arrays[0].length, 3);
    assert_eq!(objects.len(), 3);
    let run = &module.functions[0];
    assert_eq!(run.arrays.len(), 2);
    assert_eq!(run.arrays[0].length, 3);
    assert_eq!(run.arrays[1].length, 5);
    assert!(matches!(
        &run.body[0].kind,
        Stmt::AssignBooleanRecordField {
            array: 0,
            byte_offset: 0,
            value: LocatedExpr {
                kind: Expr::Binary(_, _, _),
                ..
            },
        }
    ));
    assert!(matches!(
        &run.body[1].kind,
        Stmt::AssignRecordField {
            array: 0,
            byte_offset: 4,
            bits: 32,
            ..
        }
    ));
    assert!(matches!(
        &run.body[2].kind,
        Stmt::AssignBooleanRecordField {
            array: 0,
            byte_offset: 8,
            value: LocatedExpr {
                kind: Expr::Not(_),
                ..
            },
        }
    ));
    assert!(matches!(
        &run.body[3].kind,
        Stmt::CopyRecordBytes {
            dst_array: 2,
            dst_byte_offset: 0,
            src_array: 0,
            src_byte_offset: 0,
            byte_length: 12,
            reverse: false,
        }
    ));
    assert!(matches!(
        &run.body[5].kind,
        Stmt::AssignBooleanRecordField {
            array: 1,
            byte_offset: 0,
            ..
        }
    ));
    assert!(matches!(
        &run.body[6].kind,
        Stmt::CopyRecordBytes {
            dst_array: 1,
            dst_byte_offset: 4,
            src_array: 2,
            src_byte_offset: 0,
            byte_length: 12,
            reverse: false,
        }
    ));
    assert!(matches!(
        &run.body[9].kind,
        Stmt::Return(LocatedExpr {
            kind: Expr::RecordField {
                array: 2,
                byte_offset: 4,
                bits: 32,
            },
            ..
        })
    ));
    assert_eq!(lower_module(SOURCE).unwrap(), module);
}

#[test]
fn boolean_field_reads_project_to_boolean_expressions_only() {
    let source = "MODULE BoolRead;
        TYPE R = RECORD flag: BOOLEAN; value: INTEGER END;
        VAR r: R;
        PROCEDURE Check*(n: INTEGER): INTEGER;
        VAR ok: BOOLEAN;
        BEGIN
            r.flag := n = 0;
            ok := r.flag OR (r.value > n);
            IF ok & r.flag THEN RETURN 1 END;
            RETURN 0
        END Check;
        END BoolRead.";
    let (module, _, _, _) = lower_module_with_record_objects(source).unwrap();
    let check = &module.functions[0];
    let body = &check.body;
    assert!(matches!(
        &body[1].kind,
        Stmt::Assign {
            variable: 1,
            value: LocatedExpr {
                kind: Expr::Binary(_, left, _),
                ..
            },
        } if matches!(
            left.as_ref(),
            LocatedExpr {
                kind: Expr::BooleanRecordField {
                    array: 0,
                    byte_offset: 0
                },
                ..
            }
        )
    ));
    assert!(matches!(
        &body[2].kind,
        Stmt::If {
            condition: LocatedExpr {
                kind: Expr::Binary(_, _, _),
                ..
            },
            ..
        }
    ));
}

#[test]
fn boolean_record_var_actual_and_pointer_field_fail_closed() {
    let var_source = "MODULE BoolVar;
        TYPE R = RECORD flag: BOOLEAN; value: INTEGER END;
        VAR r: R;
        PROCEDURE Bump(VAR b: BOOLEAN): INTEGER;
        BEGIN b := ~b; RETURN 1 END Bump;
        PROCEDURE Run*(n: INTEGER): INTEGER;
        BEGIN r.flag := n = 0; RETURN Bump(r.flag) END Run;
        END BoolVar.";
    let error = lower_module(var_source).unwrap_err();
    assert!(
        error.contains("VAR record actual must select a checked INTEGER leaf"),
        "{error}"
    );

    let pointer_source = "MODULE BoolPointer;
        TYPE R = RECORD flag: BOOLEAN; value: INTEGER END;
             P = POINTER TO R;
        VAR p: P;
        PROCEDURE Run*(n: INTEGER): INTEGER;
        BEGIN NEW(p); p^.value := n; RETURN p^.value END Run;
        END BoolPointer.";
    let module = lower_module(pointer_source).expect("non-BOOLEAN pointer field remains admitted");
    assert_eq!(module.pointer_globals[0].bytes, 8);
    for field in &module.functions[0].body {
        if let Stmt::AssignPointerField { bits, .. } = &field.kind {
            assert_eq!(*bits, 32);
        }
    }
    let bad_pointer = pointer_source.replace(
        "RETURN p^.value",
        "IF p^.flag THEN RETURN 1 ELSE RETURN 0 END",
    );
    let error = lower_module(&bad_pointer).unwrap_err();
    assert!(
        error.contains("BOOLEAN pointer record fields require explicit ABI admission"),
        "{error}"
    );
}
