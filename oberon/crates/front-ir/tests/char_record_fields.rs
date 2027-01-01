//! Checked CHAR private record fields use verified one-byte layout offsets
//! and dedicated CHAR leaf operations. Pointer/VAR/aggregate ABI projections
//! and non-private CHAR objects that have not been admitted stay rejected.
use oberon_front_ir::{
    lower_module, lower_module_with_record_objects, CheckedRecordFieldType, Expr, LocatedExpr,
    Stmt,
};

const SOURCE: &str = r#"MODULE CharRec;
CONST Letter = "A"; High = 0FFX;
TYPE Text = RECORD mark: CHAR; count: INTEGER; endch: CHAR END;
     Nested = RECORD head: CHAR; inner: Text; tail: BYTE END;
     Base = RECORD prefix: CHAR END;
     Derived = RECORD (Base) value: INTEGER END;
VAR gt: Text; gn: Nested; gb: Base; gd: Derived;
PROCEDURE Run*(n: INTEGER): INTEGER;
VAR lt: Text; ln: Nested; ld: Derived;
BEGIN
  lt.mark := Letter;
  lt.count := n;
  lt.endch := High;
  gt := lt;
  ln.head := gt.mark;
  ln.inner := gt;
  ln.tail := 7;
  gn := ln;
  ld.prefix := ln.head;
  ld.value := n + 5;
  gd := ld;
  gb := gd;
  IF gd.prefix = Letter THEN RETURN 1 END;
  RETURN 0
END Run;
END CharRec.
"#;

#[test]
fn char_record_fields_have_checked_one_byte_layout_and_operations() {
    let (module, exports, layouts, objects) = lower_module_with_record_objects(SOURCE).unwrap();
    assert_eq!(exports, ["Run"]);
    let text = layouts
        .iter()
        .find(|layout| layout.declaration == "CharRec.Text")
        .unwrap();
    assert_eq!((text.size_bytes, text.alignment_bytes), (12, 4));
    assert_eq!(
        text.fields.iter().map(|f| f.offset_bytes).collect::<Vec<_>>(),
        [0, 4, 8]
    );
    assert!(matches!(text.fields[0].ty, CheckedRecordFieldType::Char));
    assert!(matches!(text.fields[1].ty, CheckedRecordFieldType::Integer));
    assert!(matches!(text.fields[2].ty, CheckedRecordFieldType::Char));
    let nested = layouts
        .iter()
        .find(|layout| layout.declaration == "CharRec.Nested")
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
    assert!(matches!(nested.fields[0].ty, CheckedRecordFieldType::Char));
    assert!(matches!(
        &nested.fields[1].ty,
        CheckedRecordFieldType::Record(id) if id == "CharRec.Text"
    ));
    assert!(matches!(nested.fields[2].ty, CheckedRecordFieldType::Byte));
    let base = layouts
        .iter()
        .find(|layout| layout.declaration == "CharRec.Base")
        .unwrap();
    assert_eq!((base.size_bytes, base.alignment_bytes), (1, 1));
    assert!(matches!(base.fields[0].ty, CheckedRecordFieldType::Char));
    let derived = layouts
        .iter()
        .find(|layout| layout.declaration == "CharRec.Derived")
        .unwrap();
    assert_eq!(derived.base.as_deref(), Some("CharRec.Base"));
    assert_eq!((derived.size_bytes, derived.alignment_bytes), (8, 4));
    assert_eq!(derived.fields[0].offset_bytes, 4);
    assert!(matches!(
        derived.fields[0].ty,
        CheckedRecordFieldType::Integer
    ));
    assert_eq!(objects.len(), 7);
    assert_eq!(
        module
            .global_arrays
            .iter()
            .map(|array| array.length)
            .collect::<Vec<_>>(),
        [3, 5, 1, 2]
    );
    let run = &module.functions[0];
    assert_eq!(
        run.arrays.iter().map(|array| array.length).collect::<Vec<_>>(),
        [3, 5, 2]
    );
    let body = &run.body;
    assert!(matches!(
        &body[0].kind,
        Stmt::AssignCharRecordField {
            array: 0,
            byte_offset: 0,
            value: LocatedExpr {
                kind: Expr::Char(0x41),
                ..
            },
        }
    ));
    assert!(matches!(
        &body[1].kind,
        Stmt::AssignRecordField {
            array: 0,
            byte_offset: 4,
            bits: 32,
            ..
        }
    ));
    assert!(matches!(
        &body[2].kind,
        Stmt::AssignCharRecordField {
            array: 0,
            byte_offset: 8,
            value: LocatedExpr {
                kind: Expr::Char(0xFF),
                ..
            },
        }
    ));
    assert!(matches!(
        &body[3].kind,
        Stmt::CopyRecordBytes {
            dst_array: 3,
            dst_byte_offset: 0,
            src_array: 0,
            src_byte_offset: 0,
            byte_length: 12,
            reverse: false,
        }
    ));
    assert!(matches!(
        &body[4].kind,
        Stmt::AssignCharRecordField {
            array: 1,
            byte_offset: 0,
            value: LocatedExpr {
                kind: Expr::CharRecordField {
                    array: 3,
                    byte_offset: 0,
                },
                ..
            },
        }
    ));
    assert!(matches!(
        &body[5].kind,
        Stmt::CopyRecordBytes {
            dst_array: 1,
            dst_byte_offset: 4,
            src_array: 3,
            src_byte_offset: 0,
            byte_length: 12,
            reverse: false,
        }
    ));
    assert!(matches!(
        &body[6].kind,
        Stmt::AssignRecordField {
            array: 1,
            byte_offset: 16,
            bits: 8,
            ..
        }
    ));
    assert!(matches!(
        &body[8].kind,
        Stmt::AssignCharRecordField {
            array: 2,
            byte_offset: 0,
            value: LocatedExpr {
                kind: Expr::CharRecordField {
                    array: 1,
                    byte_offset: 0,
                },
                ..
            },
        }
    ));
    assert!(matches!(
        &body[10].kind,
        Stmt::CopyRecordBytes {
            dst_array: 6,
            dst_byte_offset: 0,
            src_array: 2,
            src_byte_offset: 0,
            byte_length: 8,
            reverse: false,
        }
    ));
    assert!(matches!(
        &body[11].kind,
        Stmt::CopyRecordBytes {
            dst_array: 5,
            dst_byte_offset: 0,
            src_array: 6,
            src_byte_offset: 0,
            byte_length: 1,
            reverse: false,
        }
    ));
    assert!(matches!(
        &body[12].kind,
        Stmt::If {
            condition: LocatedExpr {
                kind: Expr::Binary(_, left, _),
                ..
            },
            ..
        } if matches!(
            left.as_ref(),
            LocatedExpr {
                kind: Expr::CharRecordField {
                    array: 6,
                    byte_offset: 0,
                },
                ..
            }
        )
    ));
    assert_eq!(lower_module(SOURCE).unwrap(), module);
}

#[test]
fn char_field_reads_project_to_char_expressions_only() {
    let source = "MODULE CharRead;
        TYPE R = RECORD mark: CHAR; value: INTEGER END;
        VAR r: R;
        PROCEDURE Check*(n: INTEGER): INTEGER;
        BEGIN
            r.mark := \"A\";
            IF (r.mark = 41X) & (r.mark < 7FX) THEN RETURN 1 END;
            IF r.mark > 0FFX THEN RETURN 2 END;
            r.value := n;
            RETURN r.value
        END Check;
        END CharRead.";
    let (module, _, _, _) = lower_module_with_record_objects(source).unwrap();
    let body = &module.functions[0].body;
    assert!(matches!(
        &body[0].kind,
        Stmt::AssignCharRecordField {
            array: 0,
            byte_offset: 0,
            value: LocatedExpr {
                kind: Expr::Char(b'A'),
                ..
            },
        }
    ));
    fn contains_char_read(expr: &LocatedExpr) -> bool {
        match &expr.kind {
            Expr::CharRecordField {
                array: 0,
                byte_offset: 0,
            } => true,
            Expr::Binary(_, left, right) => {
                contains_char_read(left) || contains_char_read(right)
            }
            Expr::Not(inner) => contains_char_read(inner),
            _ => false,
        }
    }
    let Stmt::If { condition, .. } = &body[1].kind else {
        panic!("missing first CHAR comparison guard");
    };
    assert!(contains_char_read(condition));
    let Stmt::If { condition, .. } = &body[2].kind else {
        panic!("missing high-bit CHAR comparison guard");
    };
    assert!(contains_char_read(condition));
}

#[test]
fn char_only_record_supports_exact_one_byte_storage_and_copies() {
    let source = "MODULE CharOnly;
        TYPE Cell = RECORD code: CHAR END;
        VAR g: Cell;
        PROCEDURE Run*(n: INTEGER): INTEGER;
        VAR l: Cell;
        BEGIN
            l.code := 0FFX;
            g := l;
            l.code := 41X;
            IF g.code = 0FFX THEN
                IF l.code = 41X THEN
                    IF n = 0 THEN RETURN 0 ELSE RETURN 1 END
                END
            END;
            RETURN 2
        END Run;
        END CharOnly.";
    let (module, _, layouts, objects) = lower_module_with_record_objects(source).unwrap();
    let cell = layouts
        .iter()
        .find(|layout| layout.declaration == "CharOnly.Cell")
        .unwrap();
    assert_eq!((cell.size_bytes, cell.alignment_bytes), (1, 1));
    assert_eq!(cell.fields[0].offset_bytes, 0);
    assert!(matches!(cell.fields[0].ty, CheckedRecordFieldType::Char));
    assert_eq!(objects.len(), 2);
    assert_eq!(module.global_arrays[0].length, 1);
    assert_eq!(module.functions[0].arrays[0].length, 1);
    let body = &module.functions[0].body;
    assert!(matches!(
        &body[1].kind,
        Stmt::CopyRecordBytes {
            dst_array: 1,
            dst_byte_offset: 0,
            src_array: 0,
            src_byte_offset: 0,
            byte_length: 1,
            reverse: false,
        }
    ));
}

#[test]
fn char_record_var_pointer_and_non_private_forms_fail_closed() {
    let var_formal = "MODULE CharVar;
        TYPE R = RECORD mark: CHAR; value: INTEGER END;
        VAR r: R;
        PROCEDURE Swap(VAR c: CHAR): INTEGER;
        BEGIN RETURN 1 END Swap;
        PROCEDURE Run*(): INTEGER;
        BEGIN r.mark := \"A\"; RETURN Swap(r.mark) END Run;
        END CharVar.";
    let error = lower_module(var_formal).unwrap_err();
    assert!(
        error.contains("only value/VAR INTEGER or BOOLEAN formals"),
        "{error}"
    );

    let pointer_source = "MODULE CharPointer;
        TYPE R = RECORD mark: CHAR; value: INTEGER END;
             P = POINTER TO R;
        VAR p: P;
        PROCEDURE Run*(n: INTEGER): INTEGER;
        BEGIN NEW(p); p^.value := n; RETURN p^.value END Run;
        END CharPointer.";
    let module = lower_module(pointer_source).expect("non-CHAR pointer field remains admitted");
    assert_eq!(module.pointer_globals[0].bytes, 8);
    let bad_pointer = pointer_source.replace(
        "RETURN p^.value",
        "IF p^.mark = 41X THEN RETURN 1 ELSE RETURN 0 END",
    );
    let error = lower_module(&bad_pointer).unwrap_err();
    assert!(
        error.contains("CHAR pointer record fields require explicit ABI admission"),
        "{error}"
    );

    for source in [
        "MODULE M; TYPE R = RECORD a: ARRAY 2 OF CHAR END; VAR r: R; END M.",
        "MODULE M; VAR c: CHAR; END M.",
        "MODULE M; TYPE R = RECORD c: CHAR END; VAR r: R;
            PROCEDURE Run*(): INTEGER; VAR c: CHAR; BEGIN RETURN 0 END Run;
            END M.",
        "MODULE M; TYPE R = RECORD c: CHAR END; VAR r: R;
            PROCEDURE Run*(): CHAR; BEGIN RETURN r.c END Run;
            END M.",
        "MODULE M; TYPE R = RECORD c: CHAR END; VAR r*: R; END M.",
        "MODULE M; TYPE R* = RECORD c: CHAR END; VAR r: R; END M.",
        "MODULE M; TYPE R = RECORD c: CHAR; n: INTEGER END; VAR r: R;
            BEGIN r.c := 65 END M.",
        "MODULE M; TYPE R = RECORD c: CHAR; n: INTEGER END; VAR r: R;
            PROCEDURE Run*(): INTEGER; BEGIN RETURN r.c + 1 END Run;
            END M.",
    ] {
        assert!(
            lower_module(source).is_err(),
            "unsupported CHAR form was accepted: {source}"
        );
    }
}
