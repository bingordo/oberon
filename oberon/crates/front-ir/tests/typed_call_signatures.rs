//! Mixed scalar call metadata is derived from the same typed source formals
//! for local procedures and checked imported module interfaces.
use oberon_front_ir::{
    checked_scalar_interface,lower_module_with_record_objects_and_interfaces,
    parse_interface,render_interface,Expr,LocatedExpr,Stmt,
};

const PROVIDER:&str=r#"MODULE Ops;
PROCEDURE Mix*(VAR i:INTEGER; b:BOOLEAN; VAR flag:BOOLEAN; delta:INTEGER):BOOLEAN;
BEGIN i:=i+delta; flag:=b OR flag; RETURN flag END Mix;
END Ops."#;

const CLIENT:&str=r#"MODULE Client;
IMPORT O:=Ops;
PROCEDURE Local*(VAR i:INTEGER; b:BOOLEAN; VAR flag:BOOLEAN; delta:INTEGER):BOOLEAN;
BEGIN i:=i+delta; flag:=b OR flag; RETURN flag END Local;
PROCEDURE Use*(n:INTEGER):BOOLEAN;
VAR x:INTEGER; flag:BOOLEAN;
BEGIN
  x:=n; flag:=FALSE;
  RETURN O.Mix(x,TRUE,flag,n) & Local(x,FALSE,flag,1)
END Use;
END Client."#;

#[test]
fn local_and_imported_mixed_formals_preserve_source_order_and_scalar_abi() {
    let interface=checked_scalar_interface(PROVIDER).unwrap();
    let encoded=render_interface(&interface);
    assert!(encoded.contains("PROC Mix(VAR INTEGER; BOOLEAN; VAR BOOLEAN; INTEGER): BOOLEAN"));
    assert_eq!(parse_interface(&encoded).unwrap(),interface);
    let (module,_,_,_)=lower_module_with_record_objects_and_interfaces(
        CLIENT,&[interface]).unwrap();
    let expected_modes=[true,false,true,false];
    let expected_boolean=[false,true,true,false];
    let imported=&module.imported_procedures[0];
    assert_eq!(imported.name,"Mix");
    assert_eq!(imported.parameter_by_ref,expected_modes);
    assert_eq!(imported.boolean_parameters,expected_boolean);
    assert!(imported.returns_boolean);

    let local=&module.functions[0];
    assert_eq!(local.parameters,["i","b","flag","delta"]);
    assert_eq!(local.parameter_by_ref,expected_modes);
    assert_eq!(local.boolean_variables,[1,2]);
    assert!(local.returns_boolean);

    let use_fn=&module.functions[1];
    assert_eq!(use_fn.boolean_variables,[2]);
    let Stmt::Return(LocatedExpr {kind:Expr::Binary(_,left,right),..})=
        &use_fn.body.last().unwrap().kind else {
        panic!("expected both imported and local BOOLEAN calls");
    };
    for (call,(owner,expected_name)) in [
        (left.as_ref(),("Ops","Mix")),
        (right.as_ref(),("","Local")),
    ] {
        match &call.kind {
            Expr::ImportedCall{module,name,args,boolean_arguments,returns_boolean}
                if !owner.is_empty()=>{
                assert_eq!(module,owner);
                assert_eq!(name,expected_name);
                assert_eq!(boolean_arguments,&expected_boolean);
                assert!(*returns_boolean);
                assert!(matches!(&args[0].kind,Expr::AddressOfScalar(1)));
                assert!(matches!(&args[2].kind,Expr::AddressOfScalar(2)));
            },
            Expr::Call{name,args,boolean_arguments,returns_boolean}
                if owner.is_empty()=>{
                assert_eq!(name,expected_name);
                assert_eq!(boolean_arguments,&expected_boolean);
                assert!(*returns_boolean);
                assert!(matches!(&args[0].kind,Expr::AddressOfScalar(1)));
                assert!(matches!(&args[2].kind,Expr::AddressOfScalar(2)));
            },
            _=>panic!("checked local/import call signature diverged"),
        }
    }
}
