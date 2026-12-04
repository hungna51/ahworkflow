use ahw_core::types::{PortTypes, TypeError};

#[test]
fn t1_01_same_type_connects() {
    let t = PortTypes::default();
    for k in ["text", "json", "file", "folder"] {
        assert!(t.can_connect(k, k), "{k}");
    }
}

#[test]
fn t1_02_child_connects_to_parent() {
    let mut t = PortTypes::default();
    assert!(t.can_connect("image", "file"));
    t.register("dxf", Some("file")).unwrap();
    assert!(t.can_connect("dxf", "file"));
}

#[test]
fn t1_03_reverse_and_unrelated_rejected() {
    let t = PortTypes::default();
    for (a, b) in [
        ("file", "image"),
        ("text", "json"),
        ("json", "text"),
        ("file", "folder"),
    ] {
        assert!(!t.can_connect(a, b), "{a}->{b}");
    }
}

#[test]
fn t1_04_unknown_parent_rejected() {
    let mut t = PortTypes::default();
    let err = t.register("dxf", Some("nope")).unwrap_err();
    assert!(matches!(err, TypeError::UnknownParent { .. }));
    assert!(!t.can_connect("dxf", "file"));
}

#[test]
fn qa_grandchild_connects_transitively_and_duplicate_rejected() {
    let mut t = PortTypes::default();
    t.register("dxf", Some("file")).unwrap();
    t.register("dxf2", Some("dxf")).unwrap();
    assert!(t.can_connect("dxf2", "file"));
    assert!(!t.can_connect("file", "dxf2"));
    assert!(!t.can_connect("nope", "nope"));
    assert_eq!(
        t.register("dxf", None),
        Err(TypeError::Duplicate("dxf".into()))
    );
}
